use crate::{browser, clipboard, dns};
use std::{collections::HashSet, fs, path::{Path, PathBuf}, time::{Duration,SystemTime}};
use cap_std::{ambient_authority, fs::Dir};

#[derive(Clone,Copy)]
pub enum Kind { Files, Cookies(bool), History, Dns, Clipboard, #[cfg(windows)] RunHistory }
#[derive(Clone)]
pub struct Target { pub group:String, pub label:String, pub paths:Vec<PathBuf>, pub kind:Kind, browser:Option<String> }
fn add(out:&mut Vec<Target>,group:&str,label:&str,paths:Vec<PathBuf>,kind:Kind,browser:Option<&str>){
    out.push(Target{group:group.into(),label:label.into(),paths,kind,browser:browser.map(str::to_owned)});
}
pub fn targets()->Vec<Target>{
    let mut out=Vec::new();
    let mut temps=Vec::new();
    #[cfg(windows)] {
        temps.push(("User TEMP / TMP",std::env::temp_dir()));
        for key in ["TEMP","TMP"] {if let Some(p)=std::env::var_os(key){temps.push((key,PathBuf::from(p)));}}
        temps.push(("User temporary files",crate::platform::local_app_data().join("Temp")));
        if let Some(root)=std::env::var_os("SystemRoot"){temps.push(("Windows Temp",PathBuf::from(root).join("Temp")));}
    }
    #[cfg(unix)] {
        temps.push(("System temporary files",PathBuf::from(if cfg!(target_os="macos"){"/private/tmp"}else{"/tmp"})));
        if let Some(cache)=dirs::cache_dir(){let thumbnails=cache.join("thumbnails");if thumbnails.is_dir(){add(&mut out,"System","Thumbnail cache",vec![thumbnails],Kind::Files,None);}}
    }
    let mut seen=HashSet::new();
    for (label,p) in temps {
        // Reject misconfigured variables such as a drive root or Documents.
        if p.is_absolute() && p.file_name().and_then(|s|s.to_str()).is_some_and(|s| ["temp","tmp"].iter().any(|n|s.eq_ignore_ascii_case(n))) && seen.insert(p.to_string_lossy().to_lowercase()){
            add(&mut out,"System",label,vec![p],Kind::Files,None);
        }
    }
    for b in browser::detect_browsers(){
        for p in b.profiles {
            let group=format!("{}  /  {}",b.summary.name,p.file_name().unwrap_or_default().to_string_lossy());
            let id=Some(b.summary.id.as_str());
            let gecko=b.summary.engine=="gecko";
            let names:&[&str]=if gecko {&["cache2","startupCache","shader-cache"]}else{&["Cache","Code Cache","GPUCache","DawnCache","Media Cache","Service Worker/CacheStorage"]};
            let mut bases=vec![p.clone()];
            if let (Some(config),Some(cache))=(dirs::config_dir(),dirs::cache_dir()) {if let Ok(rel)=p.strip_prefix(config){bases.push(cache.join(rel));}}
            #[cfg(windows)] if let Ok(rel)=p.strip_prefix(crate::platform::roaming_app_data()){bases.push(crate::platform::local_app_data().join(rel));}
            #[cfg(target_os="linux")] if gecko {if let Some(home)=dirs::home_dir(){if let Ok(rel)=p.strip_prefix(home.join(".mozilla")){bases.push(home.join(".cache/mozilla").join(rel));}}}
            let paths=bases.iter().flat_map(|base|names.iter().map(move |n|base.join(n))).collect();
            add(&mut out,&group,"Cache files",paths,Kind::Files,id);
            let paths=if gecko {vec![p.join("cookies.sqlite")]}else{vec![p.join("Network/Cookies"),p.join("Cookies")]};
            add(&mut out,&group,"Cookies · signs you out",paths,Kind::Cookies(gecko),id);
            if !gecko {add(&mut out,&group,"Browsing history · all visits",vec![p.join("History")],Kind::History,id);}
        }
    }
    if let Some(home)=dirs::home_dir(){
        #[cfg(unix)] add(&mut out,"Activity","Shell history",[".bash_history",".zsh_history",".python_history"].iter().map(|n|home.join(n)).collect(),Kind::Files,None);
        #[cfg(target_os="linux")] add(&mut out,"Activity","Recently opened files",vec![home.join(".local/share/recently-used.xbel")],Kind::Files,None);
        #[cfg(target_os="macos")] add(&mut out,"Activity","Finder recent items",vec![home.join("Library/Application Support/com.apple.sharedfilelist")],Kind::Files,None);
        #[cfg(windows)] {
            let _=home;
            let base=crate::platform::roaming_app_data();
            add(&mut out,"Activity","Explorer recent files",vec![base.join("Microsoft/Windows/Recent")],Kind::Files,None);
            add(&mut out,"Activity","PowerShell history",vec![base.join("Microsoft/Windows/PowerShell/PSReadLine/ConsoleHost_history.txt")],Kind::Files,None);
            add(&mut out,"Activity","Run dialog history",vec![],Kind::RunHistory,None);
        }
    }
    add(&mut out,"System","DNS resolver cache",vec![],Kind::Dns,None);
    add(&mut out,"Activity","Current clipboard",vec![],Kind::Clipboard,None);
    out
}

fn safe_path(path:&Path)->bool {
    path.is_absolute() && !path.components().any(|c|matches!(c,std::path::Component::ParentDir)) &&
    path.ancestors().all(|a|fs::symlink_metadata(a).is_ok_and(|m|{
        #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes() & 0x400 != 0{return false;}}
        !m.file_type().is_symlink()
    }))
}
#[derive(Clone)]
struct Entry { path:PathBuf, len:u64, modified:SystemTime }
fn entry(path:&Path)->Option<Entry>{
    let m=fs::symlink_metadata(path).ok()?;
    #[cfg(unix)] {use std::os::unix::fs::MetadataExt;if m.uid()!=unsafe{libc::geteuid()}{return None;}}
    if !m.is_file() || !safe_path(path){return None;}
    Some(Entry{path:path.into(),len:m.len(),modified:m.modified().ok()?})
}
pub struct Plan {target:Target, entries:Vec<Entry>,pub skipped:usize}
impl Plan{
    pub fn name(&self)->String{format!("{} / {}",self.target.group,self.target.label)}
    pub fn count(&self)->usize{self.entries.len()}
    pub fn bytes(&self)->u64{if matches!(self.target.kind,Kind::Files){self.entries.iter().map(|e|e.len).sum()}else{0}}
}
pub fn scan(targets:Vec<Target>,days:u64)->Vec<Plan>{
    let cutoff=SystemTime::now()-Duration::from_secs(days*86400);
    let mut seen=HashSet::new();
    let mut plans=Vec::new();
    for target in targets{
        let mut stack=target.paths.clone();
        let mut entries=Vec::new();
        let mut skipped=0;
        while let Some(path)=stack.pop(){
            let m=match fs::symlink_metadata(&path){Ok(v)=>v,Err(e)=>{if e.kind()!=std::io::ErrorKind::NotFound{skipped+=1;}continue}};
            if !safe_path(&path){skipped+=1;continue;}
            if m.is_dir() && matches!(target.kind,Kind::Files){
                #[cfg(unix)] {use std::os::unix::fs::MetadataExt;if !target.paths.contains(&path) && m.uid()!=unsafe{libc::geteuid()}{skipped+=1;continue;}}
                match fs::read_dir(path){Ok(list)=>for item in list{match item{Ok(i)=>stack.push(i.path()),Err(_)=>skipped+=1}},Err(_)=>skipped+=1}
            }else if let Some(e)=entry(&path){
                if (!matches!(target.kind,Kind::Files)||days==0||e.modified<=cutoff) && seen.insert(path){entries.push(e);}
            }else{skipped+=1;}
        }
        plans.push(Plan{target,entries,skipped});
    } plans
}

fn clear_db(path:&Path,kind:Kind)->Result<(),String>{
    use rusqlite::{Connection,OpenFlags};
    let mut db=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(|e|e.to_string())?;
    let tx=db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|e|e.to_string())?;
    let sql=match kind{Kind::Cookies(true)=>"DELETE FROM moz_cookies",Kind::Cookies(false)=>"DELETE FROM cookies",Kind::History=>"DELETE FROM visits; DELETE FROM urls;",_=>return Err("Invalid database target".into())};
    tx.execute_batch(sql).map_err(|e|e.to_string())?;
    tx.commit().map_err(|e|e.to_string())
}
pub fn apply(plans:Vec<Plan>)->Vec<String>{
    let mut reports=Vec::new();
    for plan in plans {
        let name=plan.name();
        if plan.target.browser.as_ref().is_some_and(|id|browser::is_browser_running(id)){reports.push(format!("{name} — skipped; close the browser and scan again."));continue;}
        let action=match plan.target.kind{
            Kind::Dns=>{let r=dns::flush_dns();Some(if r.ok{Ok(())}else{Err(r.output)})},
            Kind::Clipboard=>Some(clipboard::clear()),
            #[cfg(windows)] Kind::RunHistory=>Some(std::process::Command::new("reg.exe").args(["delete",r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU","/va","/f"]).output().map_err(|e|e.to_string()).and_then(|o|if o.status.success(){Ok(())}else{Err(String::from_utf8_lossy(&o.stderr).into_owned())})),
            _=>None
        };
        if let Some(r)=action{reports.push(format!("{name} — {}",r.err().unwrap_or_else(||"done".into())));continue;}
        let mut done=0;let mut skipped=plan.skipped;let mut bytes=0;
        for e in plan.entries{
            if !entry(&e.path).is_some_and(|now|now.len==e.len && now.modified==e.modified){skipped+=1;continue;}
            let result=if matches!(plan.target.kind,Kind::Files){
                let root=plan.target.paths.iter().find(|root|e.path.starts_with(root)).unwrap();
                let base=if root==&e.path{root.parent().unwrap()}else{root.as_path()};
                Dir::open_ambient_dir(base,ambient_authority()).and_then(|d|d.remove_file(e.path.strip_prefix(base).unwrap())).map_err(|err|err.to_string())
            }else{clear_db(&e.path,plan.target.kind)};
            if result.is_ok(){done+=1;if matches!(plan.target.kind,Kind::Files){bytes+=e.len;}}else{skipped+=1;}
        }
        reports.push(format!("{name} — {done} processed · {bytes} file bytes removed · {skipped} skipped"));
    } reports
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn review_excludes_new_and_changed_files(){
        let root=std::env::temp_dir().canonicalize().unwrap().join(format!("nulltrace-test-{}",std::process::id()));
        fs::create_dir(&root).unwrap();
        for f in ["keep","remove"]{fs::write(root.join(f),"before").unwrap();}
        let mut targets=vec![]; add(&mut targets,"Test","Files",vec![root.clone()],Kind::Files,None);
        let plans=scan(targets,0);assert_eq!(plans[0].count(),2);
        fs::write(root.join("keep"),"changed size").unwrap();fs::write(root.join("new"),"new").unwrap();
        apply(plans);assert!(root.join("keep").exists()&&root.join("new").exists());assert!(!root.join("remove").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
impl Plan{
    pub fn target_is_action(&self)->bool{self.target.paths.is_empty()}
}
