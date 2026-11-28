#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod browser;
mod clipboard;
mod dns;
mod engine;
mod models;
mod monitor;
mod platform;
use eframe::egui::{self, Color32, RichText};
use engine::{Plan,Target};
use std::sync::mpsc::{self,Receiver,TryRecvError};

const MINT: Color32=Color32::from_rgb(99,222,184);
fn glass()->egui::Frame{
    egui::Frame::none().fill(Color32::from_rgba_unmultiplied(54,76,95,132))
        .stroke(egui::Stroke::new(1.,Color32::from_rgba_unmultiplied(159,208,224,68)))
        .rounding(12.).inner_margin(10.)
}

fn backdrop(ui:&egui::Ui){
    let rect=ui.max_rect();
    let mut mesh=egui::Mesh::default();
    for (point,color) in [(rect.left_top(),Color32::from_rgb(18,56,63)),(rect.right_top(),Color32::from_rgb(43,42,73)),(rect.right_bottom(),Color32::from_rgb(18,24,38)),(rect.left_bottom(),Color32::from_rgb(12,25,33))]{
        mesh.colored_vertex(point,color);
    }
    mesh.add_triangle(0,1,2);
    mesh.add_triangle(0,2,3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

enum Update { Preview(Vec<Plan>), Report(Vec<String>) }
struct App {
    monitor:monitor::Monitor,
    targets:Vec<Target>, selected:Vec<bool>, days:u64, plans:Option<Vec<Plan>>,
    worker:Option<Receiver<Update>>, report:Vec<String>, status:&'static str,
}
impl App {
    fn new(cc:&eframe::CreationContext<'_>)->Self{
        let mut theme=egui::Visuals::dark();
        theme.panel_fill=Color32::from_rgb(20,27,32);
        theme.selection.bg_fill=Color32::from_rgb(25,112,93);
        cc.egui_ctx.set_visuals(theme);
        let mut style=(*cc.egui_ctx.style()).clone();
        style.spacing.item_spacing=egui::vec2(10.,9.);
        style.spacing.button_padding=egui::vec2(14.,8.);
        cc.egui_ctx.set_style(style);
        let targets=engine::targets();let selected=vec![false;targets.len()];
        Self{monitor:monitor::Monitor::new(cc.egui_ctx.clone()),targets,selected,days:7,plans:None,worker:None,report:vec![],status:"Choose what to clean"}
    }
    fn start(&mut self,ctx:&egui::Context,work:impl FnOnce()->Update+Send+'static){
        let (tx,rx)=mpsc::channel(); self.worker=Some(rx);let ctx=ctx.clone();
        std::thread::spawn(move||{let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
            .unwrap_or_else(|_|Update::Report(vec!["Operation interrupted. Scan again to check the remaining items.".into()]));
            let _=tx.send(result);ctx.request_repaint();
        });
    }
}
impl eframe::App for App{
    fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame){
        if let Some(rx)=&self.worker{
            match rx.try_recv(){
                Ok(Update::Preview(p))=>{self.plans=Some(p);self.worker=None;self.status="Review your selection";}
                Ok(Update::Report(r))=>{self.report=r;self.worker=None;self.status="Home";self.selected.fill(false);}
                Err(TryRecvError::Empty)=>{}
                Err(TryRecvError::Disconnected)=>{self.worker=None;self.status="Operation interrupted";}
            }
        }
        let busy=self.worker.is_some();
        egui::TopBottomPanel::top("top").show(ctx,|ui|{
            backdrop(ui);ui.add_space(10.);ui.horizontal(|ui|{ui.label(RichText::new("NULLTRACE").size(25.).strong().color(MINT));ui.separator();ui.label("Privacy cleaner");});ui.add_space(6.);self.monitor.draw(ui);ui.add_space(8.);
        });
        egui::TopBottomPanel::bottom("actions").show(ctx,|ui|{
            ui.add_space(5.);
            ui.horizontal_wrapped(|ui|{
                if busy {ui.spinner();ui.label(self.status);}
                else if self.plans.is_some(){
                    if ui.button("Back to selection").clicked(){self.plans=None;self.status="Choose what to clean";}
                    else if ui.button("Confirm cleanup").clicked(){
                        let p=self.plans.take().unwrap();self.status="Cleaning selected items";self.start(ctx,move||Update::Report(engine::apply(p)));
                    }
                }else{
                    let count=self.selected.iter().filter(|s|**s).count();
                    if ui.add_enabled(count>0,egui::Button::new("Preview cleanup")).clicked(){
                        let chosen=self.targets.iter().zip(&self.selected).filter(|(_,s)|**s).map(|(t,_)|t.clone()).collect();
                        let days=self.days;self.status="Scanning selected locations";self.start(ctx,move||Update::Preview(engine::scan(chosen,days)));
                    }
                    ui.label(format!("{count} selected"));
                }
            });ui.add_space(5.);
        });
        egui::CentralPanel::default().show(ctx,|ui|{
            backdrop(ui);ui.add_space(8.);ui.heading(if self.status=="Choose what to clean" {"Home"}else{self.status});ui.separator();
            egui::ScrollArea::vertical().show(ui,|ui|{
                if let Some(plans)=&self.plans{
                    ui.label("Confirming permanently applies the actions below. Close selected browsers first.");
                    for p in plans {ui.group(|ui|{
                        ui.strong(p.name());
                        if p.target_is_action(){ui.label("System action · runs once");}
                        else{ui.label(format!("{} files or databases · {:.2} MiB of file deletions · {} skipped",p.count(),p.bytes() as f64/1048576.,p.skipped));}
                    });}
                }else if !busy{
                    if !self.report.is_empty(){
                        glass().show(ui,|ui|{
                            ui.set_width(ui.available_width());
                            ui.collapsing("Last run · view results",|ui|{
                                for line in &self.report{ui.label(line);}
                            });
                        });
                    }
                    ui.heading("Choose what to clean");
                    ui.horizontal_wrapped(|ui|{
                        ui.label("File age"); for (d,s) in [(0,"Any age"),(1,"Over 1 day"),(7,"Over 7 days"),(30,"Over 30 days")]{ui.selectable_value(&mut self.days,d,s);}
                    });
                    ui.small("Cookies, browsing history and system actions always use their full scope.");
                    glass().show(ui,|ui|{
                    ui.set_width(ui.available_width());let mut last="";
                    for (i,t) in self.targets.iter().enumerate(){
                        if t.group!=last {ui.add_space(8.);ui.label(RichText::new(&t.group).color(MINT).strong());last=&t.group;}
                        ui.checkbox(&mut self.selected[i],&t.label).on_hover_text(t.paths.iter().map(|p|p.display().to_string()).collect::<Vec<_>>().join("\n"));
                    }
                    });
                }
            });
        });
    }
}
fn main()->eframe::Result<()>{
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([830.,700.]).with_min_inner_size([430.,400.]),..Default::default()};
    eframe::run_native("NullTrace",options,Box::new(|cc|Ok(Box::new(App::new(cc)))))
}
