use anyhow::{Context, Result};
use eframe::egui;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tokio::sync::mpsc;

use crate::runit::RunitManager;
use crate::service::Service;

pub async fn run_gui(manager: RunitManager) -> Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 700.0])
            .with_title("Service Manager"),
        ..Default::default()
    };

    let app = ServiceManagerApp::new(manager);
    eframe::run_native("Service Manager", options, Box::new(|_cc| Box::new(app)))
        .map_err(|e| anyhow::anyhow!("Failed to run GUI: {}", e))?;
    Ok(())
}

struct ServiceManagerApp {
    manager: Arc<Mutex<RunitManager>>,
    services: Arc<Mutex<Vec<Service>>>,
    selected: Option<usize>,
    show_logs: bool,
    log_lines: Vec<String>,
    last_refresh: std::time::Instant,
    refresh_tx: mpsc::UnboundedSender<()>,
    refresh_rx: mpsc::UnboundedReceiver<()>,
}

impl ServiceManagerApp {
    fn new(manager: RunitManager) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        let manager = Arc::new(Mutex::new(manager));
        let services = Arc::new(Mutex::new(Vec::new()));
        
        // Initial load
        {
            let mgr = manager.lock().unwrap();
            if let Ok(svcs) = mgr.list_services() {
                *services.lock().unwrap() = svcs;
            }
        }

        // Spawn background refresh task
        let mgr_clone = manager.clone();
        let svc_clone = services.clone();
        let tx_clone = tx.clone();
        thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(2));
                loop {
                    interval.tick().await;
                    let mgr = mgr_clone.lock().unwrap();
                    if let Ok(svcs) = mgr.list_services() {
                        *svc_clone.lock().unwrap() = svcs;
                        let _ = tx_clone.send(());
                    }
                }
            });
        });

        Self {
            manager,
            services,
            selected: None,
            show_logs: false,
            log_lines: Vec::new(),
            last_refresh: std::time::Instant::now(),
            refresh_tx: tx,
            refresh_rx: rx,
        }
    }
}

impl eframe::App for ServiceManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Handle refresh events
        while self.refresh_rx.try_recv().is_ok() {
            ctx.request_repaint();
        }

        // Auto-refresh
        if self.last_refresh.elapsed().as_secs() >= 2 {
            let _ = self.refresh_tx.send(());
            self.last_refresh = std::time::Instant::now();
        }

        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Service Manager");
                ui.separator();
                
                if ui.button("⟳ Refresh").clicked() {
                    let _ = self.refresh_tx.send(());
                }
                
                ui.separator();
                ui.label("Legend: ");
                ui.colored_label(egui::Color32::GREEN, "● Running");
                ui.label("  ");
                ui.colored_label(egui::Color32::RED, "○ Stopped");
                ui.label("  ");
                ui.colored_label(egui::Color32::GRAY, "[ENABLED]");
                ui.label("  ");
                ui.colored_label(egui::Color32::GRAY, "[DISABLED]");
            });
        });

        egui::SidePanel::left("service_list").show(ctx, |ui| {
            ui.heading("Services");
            ui.separator();
            
            let services = self.services.lock().unwrap().clone();
            
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (i, svc) in services.iter().enumerate() {
                    let is_selected = self.selected == Some(i);
                    let running = svc.running;
                    let enabled = svc.enabled;
                    
                    let mut text = egui::RichText::new(format!("{} {}", 
                        if running { "●" } else { "○" },
                        svc.name
                    ));
                    
                    if running {
                        text = text.color(egui::Color32::GREEN);
                    } else {
                        text = text.color(egui::Color32::RED);
                    }
                    
                    if enabled {
                        text = egui::RichText::new(format!("{} [ENABLED]", text.text())).color(text.color()).size(text.size());
                    } else {
                        text = egui::RichText::new(format!("{} [DISABLED]", text.text())).color(text.color()).size(text.size());
                    }

                    let response = ui.selectable_label(is_selected, text);
                    
                    if response.clicked() {
                        self.selected = Some(i);
                        self.show_logs = false;
                    }
                    
                    // Context menu
                    response.context_menu(|ui| {
                        if ui.button("Start").clicked() {
                            self.start_service(i);
                            ui.close_menu();
                        }
                        if ui.button("Stop").clicked() {
                            self.stop_service(i);
                            ui.close_menu();
                        }
                        if ui.button("Restart").clicked() {
                            self.restart_service(i);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Enable").clicked() {
                            self.enable_service(i);
                            ui.close_menu();
                        }
                        if ui.button("Disable").clicked() {
                            self.disable_service(i);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("View Logs").clicked() {
                            self.load_logs(i);
                            self.show_logs = true;
                            ui.close_menu();
                        }
                    });
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if self.show_logs {
                self.show_logs_panel(ui);
            } else if let Some(idx) = self.selected {
                self.show_service_details(ui, idx);
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label("Select a service from the list to view details");
                });
            }
        });
    }
}

impl ServiceManagerApp {
    fn show_service_details(&mut self, ui: &mut egui::Ui, idx: usize) {
        let services = self.services.lock().unwrap();
        if let Some(svc) = services.get(idx) {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading(&svc.name);
                ui.separator();
                
                egui::Grid::new("service_details").num_columns(2).show(ui, |ui| {
                    ui.label("Status:"); 
                    ui.colored_label(
                        if svc.running { egui::Color32::GREEN } else { egui::Color32::RED },
                        &svc.status
                    );
                    ui.end_row();
                    
                    ui.label("Enabled:"); 
                    ui.label(if svc.enabled { "Yes" } else { "No" });
                    ui.end_row();
                    
                    if let Some(pid) = svc.pid {
                        ui.label("PID:"); 
                        ui.label(pid.to_string());
                        ui.end_row();
                    }
                    
                    if let Some(log_status) = &svc.log_status {
                        ui.label("Log Status:"); 
                        ui.label(log_status);
                        ui.end_row();
                    }
                    
                    if let Some(desc) = &svc.description {
                        ui.label("Description:"); 
                        ui.label(desc);
                        ui.end_row();
                    }
                });
                
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(if svc.running { "Stop" } else { "Start" }).clicked() {
                        if svc.running {
                            self.stop_service(idx);
                        } else {
                            self.start_service(idx);
                        }
                    }
                    if ui.button("Restart").clicked() {
                        self.restart_service(idx);
                    }
                    if ui.button(if svc.enabled { "Disable" } else { "Enable" }).clicked() {
                        if svc.enabled {
                            self.disable_service(idx);
                        } else {
                            self.enable_service(idx);
                        }
                    }
                    if ui.button("View Logs").clicked() {
                        self.load_logs(idx);
                        self.show_logs = true;
                    }
                });
            });
        }
    }

    fn show_logs_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Service Logs");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    self.show_logs = false;
                }
            });
        });
        ui.separator();
        
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.log_lines.join("\n"))
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(30)
                        .desired_width(f32::INFINITY)
                        .interactive(false)
                );
            });
    }

    fn start_service(&self, idx: usize) {
        let services = self.services.lock().unwrap();
        if let Some(svc) = services.get(idx) {
            let mgr = self.manager.lock().unwrap();
            let _ = mgr.start_service(&svc.name);
            let _ = self.refresh_tx.send(());
        }
    }

    fn stop_service(&self, idx: usize) {
        let services = self.services.lock().unwrap();
        if let Some(svc) = services.get(idx) {
            let mgr = self.manager.lock().unwrap();
            let _ = mgr.stop_service(&svc.name);
            let _ = self.refresh_tx.send(());
        }
    }

    fn restart_service(&self, idx: usize) {
        let services = self.services.lock().unwrap();
        if let Some(svc) = services.get(idx) {
            let mgr = self.manager.lock().unwrap();
            let _ = mgr.restart_service(&svc.name);
            let _ = self.refresh_tx.send(());
        }
    }

    fn enable_service(&self, idx: usize) {
        let services = self.services.lock().unwrap();
        if let Some(svc) = services.get(idx) {
            let mgr = self.manager.lock().unwrap();
            let _ = mgr.enable_service(&svc.name);
            let _ = self.refresh_tx.send(());
        }
    }

    fn disable_service(&self, idx: usize) {
        let services = self.services.lock().unwrap();
        if let Some(svc) = services.get(idx) {
            let mgr = self.manager.lock().unwrap();
            let _ = mgr.disable_service(&svc.name);
            let _ = self.refresh_tx.send(());
        }
    }

    fn load_logs(&mut self, idx: usize) {
        let services = self.services.lock().unwrap();
        if let Some(svc) = services.get(idx) {
            let mgr = self.manager.lock().unwrap();
            if let Some(log_path) = mgr.get_service_log_path(&svc.name) {
                if let Ok(content) = std::fs::read_to_string(&log_path) {
                    self.log_lines = content.lines().rev().take(500).map(|s| s.to_string()).collect();
                    self.log_lines.reverse();
                }
            }
        }
    }
}