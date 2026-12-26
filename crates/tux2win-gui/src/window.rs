use crate::i18n::{tr, Language};
use crate::worker::{BackendWorker, UiEvent};
use adw::prelude::*;
use gtk::{gio, glib};
use libadwaita as adw;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use tux2win_core::device::UsbDeviceInfo;
use tux2win_core::{FileSystemType, PartitionScheme, ProgressEvent, TargetSystem, WriteJobConfig};

struct AppState {
    lang: Language,
    selected_iso: Option<PathBuf>,
    devices: Vec<UsbDeviceInfo>,
    is_writing: bool,
}

pub struct Tux2WinWindow;

impl Tux2WinWindow {
    pub fn new(app: &adw::Application) -> adw::ApplicationWindow {
        let initial_lang = Language::from_system_locale();
        let t = tr(initial_lang);

        let (ui_tx, ui_rx) = async_channel::unbounded::<UiEvent>();
        let worker = Rc::new(BackendWorker::new(ui_tx));
        let state = Rc::new(RefCell::new(AppState {
            lang: initial_lang,
            selected_iso: None,
            devices: Vec::new(),
            is_writing: false,
        }));

        // Cabeçalho com seletor de idioma (esquerda) e alternador de tema (direita)
        let header = adw::HeaderBar::new();

        let lang_model = gtk::StringList::new(&["Português", "English"]);
        let lang_dropdown = gtk::DropDown::builder()
            .model(&lang_model)
            .selected(if initial_lang == Language::PtBr { 0 } else { 1 })
            .tooltip_text(t.lang_tooltip)
            .build();
        header.pack_start(&lang_dropdown);

        let theme_btn = gtk::Button::from_icon_name("dark-mode-symbolic");
        theme_btn.set_tooltip_text(Some(t.theme_tooltip));
        theme_btn.connect_clicked(|_| {
            let sm = adw::StyleManager::default();
            if sm.is_dark() {
                sm.set_color_scheme(adw::ColorScheme::ForceLight);
            } else {
                sm.set_color_scheme(adw::ColorScheme::ForceDark);
            }
        });
        header.pack_end(&theme_btn);

        // Grupo 1: Origem e Destino
        let source_group = adw::PreferencesGroup::builder()
            .title(t.source_group_title)
            .description(t.source_group_desc)
            .build();

        let iso_row = adw::ActionRow::builder()
            .title(t.iso_row_title)
            .subtitle(t.iso_none_selected)
            .build();
        let select_iso_btn = gtk::Button::with_label(t.select_btn);
        select_iso_btn.set_valign(gtk::Align::Center);
        iso_row.add_suffix(&select_iso_btn);
        source_group.add(&iso_row);

        let device_model = gtk::StringList::new(&[t.no_usb_detected]);
        let device_row = adw::ComboRow::builder()
            .title(t.device_row_title)
            .subtitle(t.device_row_subtitle)
            .model(&device_model)
            .build();
        source_group.add(&device_row);

        // Grupo 2: Configurações de Inicialização
        let options_group = adw::PreferencesGroup::builder()
            .title(t.options_group_title)
            .build();

        let scheme_model = gtk::StringList::new(&[t.scheme_gpt, t.scheme_mbr]);
        let scheme_row = adw::ComboRow::builder()
            .title(t.scheme_row_title)
            .model(&scheme_model)
            .selected(0)
            .build();
        options_group.add(&scheme_row);

        let target_model = gtk::StringList::new(&[t.target_uefi, t.target_bios]);
        let target_row = adw::ComboRow::builder()
            .title(t.target_row_title)
            .model(&target_model)
            .selected(0)
            .sensitive(false)
            .build();
        options_group.add(&target_row);

        let fs_model = gtk::StringList::new(&[t.fs_fat32, t.fs_ntfs]);
        let fs_row = adw::ComboRow::builder()
            .title(t.fs_row_title)
            .model(&fs_model)
            .selected(0)
            .build();
        options_group.add(&fs_row);

        let label_row = adw::EntryRow::builder()
            .title(t.label_row_title)
            .text("WIN_INSTALL")
            .build();
        options_group.add(&label_row);

        let verify_row = adw::SwitchRow::builder()
            .title(t.verify_row_title)
            .subtitle(t.verify_row_subtitle)
            .active(true)
            .build();
        options_group.add(&verify_row);

        // Grupo 3: Execução e Registro
        let status_group = adw::PreferencesGroup::builder()
            .title(t.status_group_title)
            .build();

        let progress_bar = gtk::ProgressBar::builder()
            .show_text(true)
            .text(t.status_ready)
            .margin_top(6)
            .margin_bottom(6)
            .build();

        let log_buffer = gtk::TextBuffer::new(None);
        let log_view = gtk::TextView::builder()
            .buffer(&log_buffer)
            .editable(false)
            .monospace(true)
            .wrap_mode(gtk::WrapMode::WordChar)
            .height_request(130)
            .build();
        let log_scroll = gtk::ScrolledWindow::builder()
            .child(&log_view)
            .has_frame(true)
            .build();

        let start_btn = gtk::Button::builder()
            .label(t.start_btn)
            .css_classes(["suggested-action", "pill"])
            .height_request(42)
            .sensitive(false)
            .build();

        let cancel_btn = gtk::Button::builder()
            .label(t.cancel_btn)
            .css_classes(["destructive-action", "pill"])
            .height_request(42)
            .visible(false)
            .build();

        let action_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(12)
            .halign(gtk::Align::End)
            .margin_top(12)
            .build();
        action_box.append(&cancel_btn);
        action_box.append(&start_btn);

        status_group.add(&progress_bar);
        status_group.add(&log_scroll);

        let clamp = adw::Clamp::builder()
            .maximum_size(640)
            .margin_start(16)
            .margin_end(16)
            .margin_top(12)
            .margin_bottom(16)
            .build();

        let content_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(16)
            .build();
        content_box.append(&source_group);
        content_box.append(&options_group);
        content_box.append(&status_group);
        content_box.append(&action_box);
        clamp.set_child(Some(&content_box));

        let toolbar_view = adw::ToolbarView::new();
        toolbar_view.add_top_bar(&header);
        toolbar_view.set_content(Some(&clamp));

        let win = adw::ApplicationWindow::builder()
            .application(app)
            .title(t.window_title)
            .default_width(620)
            .default_height(740)
            .content(&toolbar_view)
            .build();

        // Atualização dinâmica ao trocar o idioma no DropDown
        {
            let win_lang = win.downgrade();
            let state_lang = state.clone();
            let theme_btn_l = theme_btn.clone();
            let source_group_l = source_group.clone();
            let iso_row_l = iso_row.clone();
            let select_iso_btn_l = select_iso_btn.clone();
            let device_row_l = device_row.clone();
            let device_model_l = device_model.clone();
            let options_group_l = options_group.clone();
            let scheme_row_l = scheme_row.clone();
            let scheme_model_l = scheme_model.clone();
            let target_row_l = target_row.clone();
            let target_model_l = target_model.clone();
            let fs_row_l = fs_row.clone();
            let fs_model_l = fs_model.clone();
            let label_row_l = label_row.clone();
            let verify_row_l = verify_row.clone();
            let status_group_l = status_group.clone();
            let progress_bar_l = progress_bar.clone();
            let start_btn_l = start_btn.clone();
            let cancel_btn_l = cancel_btn.clone();

            lang_dropdown.connect_selected_notify(move |dd| {
                let new_lang = if dd.selected() == 0 {
                    Language::PtBr
                } else {
                    Language::EnUs
                };
                let tr_new = tr(new_lang);

                let mut st = state_lang.borrow_mut();
                st.lang = new_lang;

                if let Some(w) = win_lang.upgrade() {
                    w.set_title(Some(tr_new.window_title));
                }
                dd.set_tooltip_text(Some(tr_new.lang_tooltip));
                theme_btn_l.set_tooltip_text(Some(tr_new.theme_tooltip));

                source_group_l.set_title(tr_new.source_group_title);
                source_group_l.set_description(Some(tr_new.source_group_desc));
                iso_row_l.set_title(tr_new.iso_row_title);
                if st.selected_iso.is_none() {
                    iso_row_l.set_subtitle(tr_new.iso_none_selected);
                }
                select_iso_btn_l.set_label(tr_new.select_btn);

                device_row_l.set_title(tr_new.device_row_title);
                device_row_l.set_subtitle(tr_new.device_row_subtitle);
                if st.devices.is_empty() {
                    while device_model_l.n_items() > 0 {
                        device_model_l.remove(0);
                    }
                    device_model_l.append(tr_new.no_usb_detected);
                }

                options_group_l.set_title(tr_new.options_group_title);
                scheme_row_l.set_title(tr_new.scheme_row_title);
                let prev_scheme = scheme_row_l.selected();
                scheme_model_l.splice(0, 2, &[tr_new.scheme_gpt, tr_new.scheme_mbr]);
                scheme_row_l.set_selected(prev_scheme);

                target_row_l.set_title(tr_new.target_row_title);
                let prev_target = target_row_l.selected();
                target_model_l.splice(0, 2, &[tr_new.target_uefi, tr_new.target_bios]);
                target_row_l.set_selected(prev_target);

                fs_row_l.set_title(tr_new.fs_row_title);
                let prev_fs = fs_row_l.selected();
                fs_model_l.splice(0, 2, &[tr_new.fs_fat32, tr_new.fs_ntfs]);
                fs_row_l.set_selected(prev_fs);

                label_row_l.set_title(tr_new.label_row_title);
                verify_row_l.set_title(tr_new.verify_row_title);
                verify_row_l.set_subtitle(tr_new.verify_row_subtitle);

                status_group_l.set_title(tr_new.status_group_title);
                if !st.is_writing {
                    progress_bar_l.set_text(Some(tr_new.status_ready));
                }
                start_btn_l.set_label(tr_new.start_btn);
                cancel_btn_l.set_label(tr_new.cancel_btn);
            });
        }

        // Regras automáticas GPT <-> MBR
        let target_row_clone = target_row.clone();
        let fs_row_clone = fs_row.clone();
        scheme_row.connect_selected_notify(move |row| {
            if row.selected() == 0 {
                target_row_clone.set_selected(0);
                target_row_clone.set_sensitive(false);
                fs_row_clone.set_selected(0);
            } else {
                target_row_clone.set_selected(1);
                target_row_clone.set_sensitive(false);
                fs_row_clone.set_selected(1);
            }
        });

        // Seleção de ISO
        let win_weak = win.downgrade();
        let state_iso = state.clone();
        let iso_row_clone = iso_row.clone();
        let start_btn_iso = start_btn.clone();
        select_iso_btn.connect_clicked(move |_| {
            let Some(parent) = win_weak.upgrade() else { return };
            let cur_lang = state_iso.borrow().lang;
            let tr_cur = tr(cur_lang);

            let filter = gtk::FileFilter::new();
            filter.set_name(Some(tr_cur.dialog_iso_filter));
            filter.add_pattern("*.iso");
            filter.add_pattern("*.ISO");

            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);

            let dialog = gtk::FileDialog::builder()
                .title(tr_cur.dialog_iso_title)
                .filters(&filters)
                .build();

            let state_cb = state_iso.clone();
            let iso_row_cb = iso_row_clone.clone();
            let start_btn_cb = start_btn_iso.clone();

            dialog.open(Some(&parent), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(path) = file.path() {
                        let file_name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        iso_row_cb.set_subtitle(&file_name);

                        let mut st = state_cb.borrow_mut();
                        st.selected_iso = Some(path);
                        start_btn_cb.set_sensitive(!st.devices.is_empty() && !st.is_writing);
                    }
                }
            });
        });

        // Botão INICIAR / START
        let win_start = win.downgrade();
        let state_start = state.clone();
        let worker_start = worker.clone();
        let device_row_start = device_row.clone();
        let scheme_row_start = scheme_row.clone();
        let fs_row_start = fs_row.clone();
        let label_row_start = label_row.clone();
        let verify_row_start = verify_row.clone();
        let start_btn_clone = start_btn.clone();
        let cancel_btn_clone = cancel_btn.clone();

        start_btn.connect_clicked(move |_| {
            let Some(parent) = win_start.upgrade() else { return };
            let st = state_start.borrow();
            let cur_lang = st.lang;
            let tr_cur = tr(cur_lang);
            let Some(iso_path) = st.selected_iso.clone() else { return };
            let idx = device_row_start.selected() as usize;
            let Some(target_dev) = st.devices.get(idx).cloned() else { return };
            drop(st);

            let scheme = if scheme_row_start.selected() == 0 {
                PartitionScheme::Gpt
            } else {
                PartitionScheme::Mbr
            };
            let target_sys = if scheme == PartitionScheme::Gpt {
                TargetSystem::UefiNonCsm
            } else {
                TargetSystem::BiosOrUefiCsm
            };
            let fs = if fs_row_start.selected() == 0 {
                FileSystemType::Fat32
            } else {
                FileSystemType::Ntfs
            };

            let config = WriteJobConfig {
                iso_path,
                target_device: target_dev.clone(),
                partition_scheme: scheme,
                target_system: target_sys,
                file_system: fs,
                volume_label: label_row_start.text().to_string(),
                verify_after_write: verify_row_start.is_active(),
            };

            if let Err(validation_err) = config.validate() {
                let err_dlg = adw::AlertDialog::builder()
                    .heading(tr_cur.invalid_cfg_title)
                    .body(&validation_err)
                    .build();
                err_dlg.add_response("ok", tr_cur.understood_btn);
                err_dlg.present(Some(&parent));
                return;
            }

            let warning_msg = match cur_lang {
                Language::PtBr => format!(
                    "TODOS OS DADOS NO DISPOSITIVO ABAIXO SERÃO PERMANENTEMENTE APAGADOS:\n\n\
                     • Modelo: {} {}\n\
                     • Identificador: {}\n\
                     • Capacidade: {}\n\n\
                     Deseja formatar e iniciar a gravação?",
                    target_dev.vendor,
                    target_dev.model,
                    target_dev.device_node,
                    target_dev.format_size()
                ),
                Language::EnUs => format!(
                    "ALL DATA ON THE DEVICE BELOW WILL BE PERMANENTLY ERASED:\n\n\
                     • Model: {} {}\n\
                     • Identifier: {}\n\
                     • Capacity: {}\n\n\
                     Do you want to format and start writing?",
                    target_dev.vendor,
                    target_dev.model,
                    target_dev.device_node,
                    target_dev.format_size()
                ),
            };

            let confirm_dlg = adw::AlertDialog::builder()
                .heading(tr_cur.confirm_title)
                .body(&warning_msg)
                .build();
            confirm_dlg.add_response("cancel", tr_cur.confirm_cancel);
            confirm_dlg.add_response("confirm", tr_cur.confirm_proceed);
            confirm_dlg.set_response_appearance("confirm", adw::ResponseAppearance::Destructive);
            confirm_dlg.set_default_response(Some("cancel"));

            let worker_exec = worker_start.clone();
            let state_exec = state_start.clone();
            let start_b = start_btn_clone.clone();
            let cancel_b = cancel_btn_clone.clone();

            confirm_dlg.choose(&parent, gio::Cancellable::NONE, move |resp| {
                if resp == "confirm" {
                    state_exec.borrow_mut().is_writing = true;
                    start_b.set_visible(false);
                    cancel_b.set_visible(true);
                    worker_exec.start_write_job(config);
                }
            });
        });

        let worker_cancel = worker.clone();
        cancel_btn.connect_clicked(move |btn| {
            btn.set_sensitive(false);
            worker_cancel.request_cancel();
        });

        // Receptor de eventos do backend
        let state_ui = state.clone();
        let device_model_ui = device_model.clone();
        let start_btn_ui = start_btn.clone();
        let cancel_btn_ui = cancel_btn.clone();
        let progress_ui = progress_bar.clone();
        let log_buf_ui = log_buffer.clone();
        let win_ui = win.downgrade();

        glib::spawn_future_local(async move {
            while let Ok(event) = ui_rx.recv().await {
                let tr_cur = tr(state_ui.borrow().lang);
                match event {
                    UiEvent::DevicesUpdated(devs) => {
                        while device_model_ui.n_items() > 0 {
                            device_model_ui.remove(0);
                        }
                        if devs.is_empty() {
                            device_model_ui.append(tr_cur.no_usb_detected);
                        } else {
                            for d in &devs {
                                let label = format!(
                                    "{} {} ({}) [{}]",
                                    d.vendor,
                                    d.model,
                                    d.format_size(),
                                    d.device_node
                                );
                                device_model_ui.append(&label);
                            }
                        }
                        let mut st = state_ui.borrow_mut();
                        st.devices = devs;
                        start_btn_ui.set_sensitive(
                            st.selected_iso.is_some() && !st.devices.is_empty() && !st.is_writing,
                        );
                    }
                    UiEvent::JobProgress(prog) => match prog {
                        ProgressEvent::StageChanged(stage) => {
                            progress_ui.set_text(Some(&stage));
                            append_log(&log_buf_ui, &format!("[STAGE] {}", stage));
                        }
                        ProgressEvent::Progress { fraction, current_file } => {
                            progress_ui.set_fraction(fraction);
                            progress_ui.set_text(Some(&format!(
                                "{:.0}% — {}",
                                fraction * 100.0,
                                current_file
                            )));
                        }
                        ProgressEvent::Log(msg) => {
                            append_log(&log_buf_ui, &msg);
                        }
                        ProgressEvent::Completed { verified } => {
                            state_ui.borrow_mut().is_writing = false;
                            progress_ui.set_fraction(1.0);
                            progress_ui.set_text(Some(tr_cur.done_title));
                            start_btn_ui.set_visible(true);
                            start_btn_ui.set_sensitive(true);
                            cancel_btn_ui.set_visible(false);
                            cancel_btn_ui.set_sensitive(true);

                            let summary = if verified {
                                tr_cur.done_verified
                            } else {
                                tr_cur.done_unverified
                            };
                            append_log(&log_buf_ui, &format!("[OK] {}", summary));

                            if let Some(parent) = win_ui.upgrade() {
                                let done_dlg = adw::AlertDialog::builder()
                                    .heading(tr_cur.done_title)
                                    .body(summary)
                                    .build();
                                done_dlg.add_response("ok", tr_cur.close_btn);
                                done_dlg.present(Some(&parent));
                            }
                        }
                        ProgressEvent::Failed(err) => {
                            state_ui.borrow_mut().is_writing = false;
                            progress_ui.set_text(Some(tr_cur.failed_status));
                            start_btn_ui.set_visible(true);
                            start_btn_ui.set_sensitive(true);
                            cancel_btn_ui.set_visible(false);
                            cancel_btn_ui.set_sensitive(true);
                            append_log(&log_buf_ui, &format!("[ERROR] {}", err));
                        }
                    },
                }
            }
        });

        worker.start_device_monitor();
        win
    }
}

fn append_log(buffer: &gtk::TextBuffer, line: &str) {
    let mut end = buffer.end_iter();
    buffer.insert(&mut end, &format!("{}\n", line));
}
