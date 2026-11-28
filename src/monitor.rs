use eframe::egui;
use std::{sync::{Arc,Mutex,mpsc},time::Duration};
use sysinfo::System;

#[derive(Clone,Copy,Default)]
struct Sample {
    cpu: Option<f32>,
    memory: Option<(u64,u64)>,
    disk: Option<(u64,u64)>,
}

pub struct Monitor {
    current: Arc<Mutex<Sample>>,
    _lifetime: mpsc::Sender<()>,
}

impl Monitor {
    pub fn new(ctx: egui::Context) -> Self {
        let current=Arc::new(Mutex::new(Sample::default()));
        let shared=Arc::clone(&current);
        let (lifetime,stop)=mpsc::channel();
        std::thread::spawn(move || {
            let mut system=System::new();
            let home=dirs::home_dir();
            let mut warmed=false;
            loop {
                system.refresh_cpu();
                system.refresh_memory();
                let disk=home.as_ref().and_then(|path|{
                    let total=fs2::total_space(path).ok()?;
                    let free=fs2::free_space(path).ok()?;
                    (total>0).then_some((total.saturating_sub(free),total))
                });
                let sample=Sample{
                    cpu:(warmed && !system.cpus().is_empty()).then(||system.global_cpu_info().cpu_usage()),
                    memory:(system.total_memory()>0).then(||(system.used_memory(),system.total_memory())),
                    disk,
                };
                *shared.lock().unwrap()=sample;
                ctx.request_repaint();
                warmed=true;
                if !matches!(stop.recv_timeout(Duration::from_secs(2)),Err(mpsc::RecvTimeoutError::Timeout)){break;}
            }
        });
        Self{current,_lifetime:lifetime}
    }

    pub fn draw(&self,ui:&mut egui::Ui){
        let sample=*self.current.lock().unwrap();
        ui.columns(3,|cols|{
            meter(&mut cols[0],"CPU",sample.cpu.map(|v|(v/100.,format!("{v:.0}%"))),crate::MINT);
            meter(&mut cols[1],"RAM",capacity(sample.memory),egui::Color32::from_rgb(133,181,255));
            meter(&mut cols[2],"Home drive",capacity(sample.disk),egui::Color32::from_rgb(194,164,255));
        });
    }
}
fn capacity(value:Option<(u64,u64)>)->Option<(f32,String)>{
    let (used,total)=value?;
    let gib=1073741824.;
    Some((used as f32 / total as f32,format!("{:.1} / {:.1} GiB",used as f64/gib,total as f64/gib)))
}
fn meter(ui:&mut egui::Ui,label:&str,value:Option<(f32,String)>,color:egui::Color32){
    crate::glass().show(ui,|ui|{
        ui.small(label);
        let (fraction,text)=value.unwrap_or((0.,"—".into()));
        ui.label(egui::RichText::new(text).strong());
        ui.add(egui::ProgressBar::new(fraction.clamp(0.,1.)).desired_width(ui.available_width()).desired_height(4.).fill(color));
    });
}
