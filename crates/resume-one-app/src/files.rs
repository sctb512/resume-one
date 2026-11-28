use std::path::PathBuf;

use crate::i18n::tr;
use gpui::{
    App, Context, IntoElement, KeyBinding, Menu, MenuItem, PathPromptOptions, PromptLevel,
    ScrollStrategy, UniformListScrollHandle, Window, actions, div, prelude::*, px, uniform_list,
};

use crate::appearance_ui::ShowAppearance;
use crate::editor_ui::{FormatJson, Save, SaveAs, SearchJson, ToggleSource};
use crate::export_ui::{ExportDocx, ExportMarkdown, ExportPdf, ExportText};
use crate::theme_manager::ManageThemes;
use crate::update_ui::CheckUpdates;
use crate::workspace::OpenedFile;
use crate::workspace::OpenedPath;
use crate::{ResumeOne, color};
use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};

actions!(
    resume_one,
    [
        OpenFile,
        OpenDirectory,
        NewResume,
        ToggleFiles,
        DismissFiles,
        NextFile,
        PreviousFile,
        ChooseFile,
        RefreshFolder,
        Quit
    ]
);

#[derive(Default)]
pub(super) struct FileUi {
    pub open: bool,
    pub busy: bool,
    pub loading: bool,
    pub load_generation: u64,
    pub reads_in_flight: usize,
    pub selected: usize,
    pub scroll: UniformListScrollHandle,
    pub recent_scroll: UniformListScrollHandle,
    pub open_actions: bool,
}

fn register_bindings(cx: &mut App) {
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    cx.bind_keys([
        KeyBinding::new(&format!("{modifier}-o"), OpenFile, Some("ResumeOne")),
        KeyBinding::new(&format!("{modifier}-n"), NewResume, Some("ResumeOne")),
        KeyBinding::new(
            &format!("{modifier}-shift-o"),
            OpenDirectory,
            Some("ResumeOne"),
        ),
        KeyBinding::new(&format!("{modifier}-p"), ToggleFiles, Some("ResumeOne")),
        KeyBinding::new("escape", DismissFiles, Some("FileSwitcher")),
        KeyBinding::new("down", NextFile, Some("FileSwitcher")),
        KeyBinding::new("up", PreviousFile, Some("FileSwitcher")),
        KeyBinding::new("enter", ChooseFile, Some("FileSwitcher")),
        KeyBinding::new(&format!("{modifier}-q"), Quit, None),
    ]);
}

pub(super) fn register(cx: &mut App) {
    register_bindings(cx);
    localize_menus(cx);
}

pub(super) fn localize_menus(cx: &mut App) {
    cx.set_menus(vec![
        Menu {
            name: "Resume One".into(),
            items: vec![
                MenuItem::action(tr("设置…"), ManageThemes),
                MenuItem::action(tr("检查更新…"), CheckUpdates),
                MenuItem::separator(),
                MenuItem::action(tr("退出 Resume One"), Quit),
            ],
        },
        Menu {
            name: tr("文件").into(),
            items: vec![
                MenuItem::action(tr("打开 JSON…"), OpenFile),
                MenuItem::action(tr("打开目录…"), OpenDirectory),
                MenuItem::action(tr("新建简历"), NewResume),
                MenuItem::separator(),
                MenuItem::action(tr("保存"), Save),
                MenuItem::action(tr("另存为…"), SaveAs),
                MenuItem::separator(),
                MenuItem::action(tr("导出 PDF…"), ExportPdf),
                MenuItem::action(tr("导出 DOCX…"), ExportDocx),
                MenuItem::action(tr("导出纯文本…"), ExportText),
                MenuItem::action(tr("导出 Markdown…"), ExportMarkdown),
                MenuItem::separator(),
                MenuItem::action(tr("切换文件"), ToggleFiles),
                MenuItem::action(tr("刷新目录"), RefreshFolder),
            ],
        },
        Menu {
            name: tr("编辑").into(),
            items: vec![
                MenuItem::action(tr("撤销"), Undo),
                MenuItem::action(tr("重做"), Redo),
                MenuItem::separator(),
                MenuItem::action(tr("剪切"), Cut),
                MenuItem::action(tr("复制"), Copy),
                MenuItem::action(tr("粘贴"), Paste),
                MenuItem::action(tr("全选"), SelectAll),
                MenuItem::separator(),
                MenuItem::action(tr("查找 JSON…"), SearchJson),
                MenuItem::action(tr("格式化 JSON"), FormatJson),
            ],
        },
        Menu {
            name: tr("视图").into(),
            items: vec![MenuItem::action(tr("切换源码与预览"), ToggleSource)],
        },
        Menu {
            name: tr("主题").into(),
            items: vec![
                MenuItem::action(tr("外观设置…"), ShowAppearance),
                MenuItem::separator(),
                MenuItem::action(tr("管理主题…"), ManageThemes),
            ],
        },
    ]);
}

impl ResumeOne {
    fn scroll_to_selected_file(&self) {
        let folder_count = self
            .model
            .folder
            .as_ref()
            .map_or(0, |folder| folder.files.len());
        if self.files.selected < folder_count {
            self.files
                .scroll
                .scroll_to_item(self.files.selected, ScrollStrategy::Center);
        } else {
            self.files.recent_scroll.scroll_to_item(
                self.files.selected.saturating_sub(folder_count),
                ScrollStrategy::Center,
            );
        }
    }

    fn recent_file_candidates(&self) -> Vec<PathBuf> {
        self.theme_store
            .as_ref()
            .map(|store| {
                store
                    .recent_files()
                    .iter()
                    .filter(|path| {
                        self.model
                            .folder
                            .as_ref()
                            .is_none_or(|folder| !folder.files.contains(path))
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn remember_file(&mut self, path: &std::path::Path) {
        if let Some(store) = &mut self.theme_store
            && let Err(message) = store.remember_file(path)
        {
            store.warnings.push(format!("无法记录最近文件：{message}"));
        }
    }

    pub(super) fn new_resume(
        &mut self,
        _: &NewResume,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.theme_manager_open
            || self.files.busy
            || self.export_busy
            || self.editor.as_ref().is_some_and(|e| e.saving)
        {
            return;
        }
        self.after_theme_guard(window, cx, |app, window, cx| {
            app.new_resume_confirmed(window, cx);
        });
    }

    fn new_resume_confirmed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme_manager_open
            || self.files.busy
            || self.export_busy
            || self.editor.as_ref().is_some_and(|e| e.saving)
        {
            return;
        }
        if !self.ensure_editor(window, cx) || self.recovery_pending {
            return;
        }
        self.files.open = false;
        self.export_menu_open = false;
        self.close_drawer();
        let has_draft = match self.editor.as_ref().unwrap().store.load() {
            Ok(draft) => draft.is_some(),
            Err(message) => {
                self.editor_warning(tr("无法读取恢复草稿"), &message, window, cx);
                return;
            }
        };
        if has_draft || self.editor.as_ref().is_some_and(|e| e.buffer.is_dirty()) {
            self.files.busy = true;
            let choice = window.prompt(
                PromptLevel::Warning,
                tr("当前简历有未保存的更改"),
                Some(tr("可取消后先保存；新建不会覆盖当前磁盘文件。")),
                &[tr("继续编辑"), tr("丢弃更改并新建")],
                cx,
            );
            cx.spawn_in(window, async move |this, cx| {
                let answer = choice.await.ok();
                this.update_in(cx, |this, window, cx| {
                    this.files.busy = false;
                    if answer == Some(1) {
                        this.apply_new_document(window, cx);
                    } else {
                        this.focus_current(window, cx);
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
            cx.notify();
            return;
        }
        self.apply_new_document(window, cx);
    }

    fn discard_current_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(editor) = &mut self.editor {
            editor.generation += 1;
            if let Err(message) = editor.store.clear_if_newer(editor.generation) {
                self.editor_warning(tr("无法丢弃草稿"), &message, window, cx);
                return false;
            }
        }
        true
    }

    fn apply_new_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme_editor.is_some() || self.theme_editor_loading {
            self.close_theme_editor(window, cx);
        }
        if !self.discard_current_draft(window, cx) {
            return;
        }
        self.clear_inline();
        self.cancel_insertion();
        self.hovered_theme = None;
        self.theme_hover_generation += 1;
        self.theme_hover_candidate = None;
        self.online.cancel_interaction();
        self.preview_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.original_preview.reset_document();
        self.source_return_position = None;
        self.model.new_document();
        self.theme_restore_epoch = self.theme_restore_epoch.wrapping_add(1);
        self.model.presentation_language = crate::i18n::language();
        self.export_language = self.model.presentation_language;
        self.reset_editor_for_new_document(window, cx);
        self.source_mode = false;
        self.begin_mode_transition();
        window.set_window_title(tr("未命名简历 — Resume One · 简里"));
        self.open_pinned_inline("basics", None, window, cx);
        self.focus_inline_first(window, cx);
        cx.notify();
    }

    pub(super) fn open_file(&mut self, _: &OpenFile, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt_path(false, window, cx);
    }

    pub(super) fn open_directory(
        &mut self,
        _: &OpenDirectory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prompt_path(true, window, cx);
    }

    fn prompt_path(&mut self, directory: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme_manager_open
            || self.files.busy
            || self.export_busy
            || self.editor.as_ref().is_some_and(|editor| editor.saving)
        {
            return;
        }
        self.close_drawer();
        self.files.busy = true;
        self.files.open = false;
        self.hovered_theme = None;
        self.online.cancel_interaction();
        cx.notify();
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: !directory,
            directories: directory,
            multiple: false,
            prompt: Some(
                if directory {
                    tr("打开目录")
                } else {
                    tr("打开 JSON")
                }
                .into(),
            ),
        });
        cx.spawn_in(window, async move |this, cx| {
            let choice = match choice.await {
                Ok(Ok(paths)) => Ok(paths.and_then(|paths| paths.into_iter().next())),
                Ok(Err(error)) => Err(format!("无法打开选择窗口：{error}")),
                Err(_) => Err(tr("选择窗口已关闭，请重试。").into()),
            };
            this.update_in(cx, |this, window, cx| {
                this.files.busy = false;
                match choice {
                    Ok(Some(path)) => this.load_path(path, window, cx),
                    Ok(None) => this.finish_open(None, window, cx),
                    Err(error) => this.finish_open(Some(Err(error)), window, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn load_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.read_path(path, false, window, cx);
    }

    pub(super) fn restore_folder(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.read_path(path, true, window, cx);
    }

    fn read_path(
        &mut self,
        path: PathBuf,
        restore_folder: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.files.busy
            || self.export_busy
            || self.editor.as_ref().is_some_and(|editor| editor.saving)
        {
            return;
        }
        if self.files.reads_in_flight >= 2 {
            self.editor_warning(
                tr("读取尚未结束"),
                tr("仍有两次系统读取尚未结束，请稍后再试。"),
                window,
                cx,
            );
            return;
        }
        let generation = self.begin_read(cx);
        let task = cx.background_executor().spawn(async move {
            if restore_folder {
                crate::workspace::LocalFolder::scan(&path).map(OpenedPath::Folder)
            } else {
                OpenedPath::read(&path)
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| {
                this.finish_read(generation, restore_folder, result, window, cx)
            })
            .ok();
        })
        .detach();
    }

    fn begin_read(&mut self, cx: &mut Context<Self>) -> u64 {
        self.files.busy = true;
        self.files.loading = true;
        self.files.load_generation = self.files.load_generation.wrapping_add(1);
        self.files.reads_in_flight += 1;
        self.files.open = false;
        self.hovered_theme = None;
        self.online.cancel_interaction();
        cx.notify();
        self.files.load_generation
    }

    fn finish_read(
        &mut self,
        generation: u64,
        restore_folder: bool,
        result: Result<OpenedPath, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.files.reads_in_flight = self.files.reads_in_flight.saturating_sub(1);
        if !self.files.loading || generation != self.files.load_generation {
            return;
        }
        if restore_folder {
            self.files.loading = false;
            self.files.busy = false;
            // Restoring the browsing scope never opens a chooser or replaces
            // the current document, including when the directory went away.
            if let Ok(OpenedPath::Folder(folder)) = result {
                self.model.folder = Some(folder);
            }
            cx.notify();
        } else {
            self.finish_open(Some(result), window, cx);
        }
    }

    pub(super) fn cancel_read(&mut self, cx: &mut Context<Self>) {
        if !self.files.loading {
            return;
        }
        self.files.load_generation = self.files.load_generation.wrapping_add(1);
        self.files.loading = false;
        self.files.busy = false;
        cx.notify();
    }

    pub(super) fn loading_notice(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = crate::chrome::Palette::new(self.shell_style());
        div()
            .id("file-loading-notice")
            .debug_selector(|| "file-loading-notice".into())
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_4()
            .py_2()
            .mx_5()
            .mt_3()
            .border_1()
            .border_color(color(palette.line))
            .rounded_md()
            .bg(color(palette.panel))
            .text_size(px(12.))
            .text_color(color(palette.muted))
            .child(tr("正在等待读取文件或目录…"))
            .child(
                div()
                    .id("cancel-file-loading")
                    .debug_selector(|| "cancel-file-loading".into())
                    .tab_index(0)
                    .focus(|v| v.bg(color(palette.soft)))
                    .hover(|v| v.bg(color(palette.soft)))
                    .cursor_pointer()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .text_color(color(palette.accent))
                    .child(tr("取消"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.cancel_read(cx);
                        this.focus_current(window, cx);
                    }))
                    .on_key_down(cx.listener(|this, event, window, cx| {
                        if crate::chrome::activation_key(event) {
                            cx.stop_propagation();
                            this.cancel_read(cx);
                            this.focus_current(window, cx);
                        }
                    })),
            )
    }

    fn finish_open(
        &mut self,
        result: Option<Result<OpenedPath, String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.files.busy = false;
        self.files.loading = false;
        match result {
            Some(Ok(OpenedPath::File(opened))) => {
                self.offer_opened_file(*opened, window, cx);
            }
            Some(Ok(OpenedPath::Folder(folder))) => {
                if let Some(store) = &mut self.theme_store
                    && let Err(message) = store.remember_folder(&folder.path)
                {
                    store.warnings.push(format!("无法记录最近目录：{message}"));
                }
                self.model.folder = Some(folder);
                self.show_file_switcher(window, cx);
            }
            Some(Err(error)) => {
                let answer = window.prompt(
                    PromptLevel::Warning,
                    tr("无法打开"),
                    Some(&error),
                    &[tr("确定")],
                    cx,
                );
                cx.spawn(async move |_, _| {
                    let _ = answer.await;
                })
                .detach();
            }
            None => {}
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    fn offer_opened_file(
        &mut self,
        opened: OpenedFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .editor
            .as_ref()
            .is_some_and(|editor| editor.buffer.is_dirty())
        {
            let choice = window.prompt(
                PromptLevel::Warning,
                tr("当前简历有未保存的更改"),
                Some(tr("可以先按 ⌘S 或 Ctrl+S 保存。")),
                &[tr("继续编辑"), tr("丢弃更改并打开")],
                cx,
            );
            cx.spawn_in(window, async move |this, cx| {
                if choice.await.ok() == Some(1) {
                    this.update_in(cx, |this, window, cx| {
                        this.apply_opened_file(opened, window, cx)
                    })
                    .ok();
                }
            })
            .detach();
        } else {
            self.apply_opened_file(opened, window, cx);
        }
    }

    fn apply_opened_file(
        &mut self,
        opened: OpenedFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.after_theme_guard(window, cx, move |app, window, cx| {
            app.apply_opened_file_confirmed(opened, window, cx);
        });
    }

    fn apply_opened_file_confirmed(
        &mut self,
        opened: OpenedFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editor.as_ref().is_some_and(|e| e.buffer.is_dirty())
            && !self.discard_current_draft(window, cx)
        {
            return;
        }
        if self.theme_editor.is_some() || self.theme_editor_loading {
            self.close_theme_editor(window, cx);
        }
        self.preview_scroll
            .set_offset(gpui::point(px(0.0), px(0.0)));
        let path = opened.path.clone();
        self.original_preview.reset_document();
        self.source_return_position = None;
        self.model.apply_opened(opened);
        self.restore_document_theme(window, cx);
        self.model.presentation_language = crate::i18n::document_language(
            &self.model.document_label,
            &self.model.document,
            crate::i18n::language(),
        );
        self.export_language = self.model.presentation_language;
        self.remember_file(&path);
        self.reset_editor_for_document(window, cx);
        if !self.model.preview_ready && !self.source_mode {
            self.toggle_source(&ToggleSource, window, cx);
        }
        window.set_window_title(&format!(
            "{} — Resume One · 简里",
            self.model.document_label
        ));
        self.focus_current(window, cx);
        cx.notify();
    }

    fn show_file_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.open = true;
        let recent = self.recent_file_candidates();
        self.files.open_actions = false;
        let folder_selected = self.model.folder.as_ref().and_then(|folder| {
            folder
                .files
                .iter()
                .position(|path| Some(path) == self.model.document_path.as_ref())
        });
        let folder_count = self
            .model
            .folder
            .as_ref()
            .map_or(0, |folder| folder.files.len());
        self.files.selected = folder_selected
            .or_else(|| {
                recent
                    .iter()
                    .position(|path| Some(path) == self.model.document_path.as_ref())
                    .map(|index| folder_count + index)
            })
            .unwrap_or(0);
        self.scroll_to_selected_file();
        window.focus(&self.focus);
        cx.notify();
    }

    pub(super) fn toggle_files(
        &mut self,
        _: &ToggleFiles,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.files.busy {
            return;
        }
        self.close_drawer();
        if self.files.open && !self.files.open_actions {
            self.dismiss_files(&DismissFiles, window, cx);
        } else {
            self.show_file_switcher(window, cx);
        }
    }

    pub(super) fn toggle_open_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.busy {
            return;
        }
        self.close_drawer();
        if self.files.open && self.files.open_actions {
            self.files.open = false;
        } else {
            self.files.open = true;
            self.files.open_actions = true;
            self.files.selected = 0;
            window.focus(&self.focus);
        }
        cx.notify();
    }

    pub(super) fn dismiss_files(
        &mut self,
        _: &DismissFiles,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.files.open = false;
        cx.notify();
    }

    pub(super) fn next_file(&mut self, _: &NextFile, _: &mut Window, cx: &mut Context<Self>) {
        let count = if self.files.open_actions {
            3 + usize::from(self.updates.installation.is_some())
        } else {
            self.model
                .folder
                .as_ref()
                .map_or(0, |folder| folder.files.len())
                + self.recent_file_candidates().len()
        };
        if self.files.open && count > 0 {
            self.files.selected = (self.files.selected + 1).min(count - 1);
            self.scroll_to_selected_file();
            cx.notify();
        }
    }

    pub(super) fn previous_file(
        &mut self,
        _: &PreviousFile,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.files.open {
            self.files.selected = self.files.selected.saturating_sub(1);
            self.scroll_to_selected_file();
            cx.notify();
        }
    }

    pub(super) fn choose_file(
        &mut self,
        _: &ChooseFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.files.open && self.files.open_actions {
            match self.files.selected {
                3 if self.updates.installation.is_some() => {
                    self.check_updates(&CheckUpdates, window, cx)
                }
                2 => self.new_resume(&NewResume, window, cx),
                _ => self.prompt_path(self.files.selected == 1, window, cx),
            }
            return;
        }
        let folder_count = self
            .model
            .folder
            .as_ref()
            .map_or(0, |folder| folder.files.len());
        let path = if self.files.selected < folder_count {
            self.model
                .folder
                .as_ref()
                .and_then(|folder| folder.files.get(self.files.selected))
                .cloned()
        } else {
            self.recent_file_candidates()
                .get(self.files.selected.saturating_sub(folder_count))
                .cloned()
        };
        if self.files.open
            && let Some(path) = path
        {
            self.load_path(path, window, cx);
        }
    }

    pub(super) fn refresh_folder(
        &mut self,
        _: &RefreshFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(folder) = &self.model.folder {
            self.load_path(folder.path.clone(), window, cx);
        }
    }

    pub(super) fn file_switcher(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &self.model.selected_style().colors;
        let (shortcut, shift_shortcut) = if cfg!(target_os = "macos") {
            ("⌘", "⌘⇧")
        } else {
            ("Ctrl+", "Ctrl+Shift+")
        };
        let mut menu = div()
            .id("file-switcher")
            .debug_selector(|| "file-switcher".to_string())
            .absolute()
            .top(px(crate::chrome::TOOLBAR_HEIGHT))
            .when(self.files.open_actions, |menu| menu.right(px(24.0)))
            .when(!self.files.open_actions, |menu| menu.left(px(160.0)))
            .w(px(if self.files.open_actions {
                260.0
            } else {
                360.0
            }))
            .max_h(px((self.viewport_height
                - crate::chrome::TOOLBAR_HEIGHT
                - 16.0)
                .max(180.0)))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .p_2()
            .gap_1()
            .rounded_lg()
            .shadow_lg()
            .border_1()
            .border_color(color(colors.border))
            .bg(color(colors.chrome))
            .text_color(color(colors.ink))
            .text_size(px(13.0))
            .occlude()
            .on_mouse_down_out(
                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                    if event.position.y >= px(crate::chrome::TOOLBAR_HEIGHT) {
                        this.dismiss_files(&DismissFiles, window, cx);
                    }
                }),
            );
        if self.files.open_actions {
            return menu
                .child(
                    div()
                        .id("open-json")
                        .debug_selector(|| "open-json".into())
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .when(self.files.selected == 0, |row| row.bg(color(colors.canvas)))
                        .hover(|row| row.bg(color(colors.canvas)))
                        .flex()
                        .justify_between()
                        .child(tr("打开 JSON…"))
                        .child(format!("{shortcut}O"))
                        .on_click(
                            cx.listener(|this, _, window, cx| {
                                this.open_file(&OpenFile, window, cx)
                            }),
                        ),
                )
                .child(
                    div()
                        .id("open-directory")
                        .debug_selector(|| "open-directory".into())
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .when(self.files.selected == 1, |row| row.bg(color(colors.canvas)))
                        .hover(|row| row.bg(color(colors.canvas)))
                        .flex()
                        .justify_between()
                        .child(tr("打开目录…"))
                        .child(format!("{shift_shortcut}O"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_directory(&OpenDirectory, window, cx)
                        })),
                )
                .child(
                    div()
                        .id("new-resume")
                        .debug_selector(|| "new-resume".into())
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .cursor_pointer()
                        .when(self.files.selected == 2, |row| row.bg(color(colors.canvas)))
                        .hover(|row| row.bg(color(colors.canvas)))
                        .flex()
                        .justify_between()
                        .child(tr("新建简历"))
                        .child(format!("{shortcut}N"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.new_resume(&NewResume, window, cx)
                        })),
                )
                .when(self.updates.installation.is_some(), |menu| {
                    menu.child(
                        div()
                            .id("check-updates")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .cursor_pointer()
                            .when(self.files.selected == 3, |row| row.bg(color(colors.canvas)))
                            .hover(|row| row.bg(color(colors.canvas)))
                            .child(self.updates.label())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.check_updates(&CheckUpdates, window, cx)
                            })),
                    )
                });
        }
        if let Some(folder) = &self.model.folder {
            menu = menu.child(
                div()
                    .px_3()
                    .py_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                folder
                                    .path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned(),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .text_color(color(colors.muted))
                                    .child(folder.path.to_string_lossy().into_owned()),
                            ),
                    )
                    .child(
                        div()
                            .id("refresh-folder")
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .child(tr("刷新"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.refresh_folder(&RefreshFolder, window, cx)
                            })),
                    ),
            );
            if folder.files.is_empty() {
                menu = menu.child(
                    div()
                        .px_3()
                        .py_4()
                        .text_color(color(colors.muted))
                        .child(tr("此目录没有 JSON 文件")),
                );
            } else {
                menu = menu.child(
                    uniform_list(
                        "folder-files",
                        folder.files.len(),
                        cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                            let colors = &this.model.selected_style().colors;
                            range
                                .map(|index| {
                                    let path =
                                        this.model.folder.as_ref().unwrap().files[index].clone();
                                    let name = path
                                        .file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .into_owned();
                                    let active = this.model.document_path.as_ref() == Some(&path);
                                    div()
                                        .id(("file", index))
                                        .w_full()
                                        .debug_selector(move || format!("file-{index}"))
                                        .h(px(36.0))
                                        .px_3()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .when(index == this.files.selected, |row| {
                                            row.bg(color(colors.canvas))
                                        })
                                        .hover(|row| row.bg(color(colors.canvas)))
                                        .child(div().flex_1().min_w_0().truncate().child(name))
                                        .child(if active { "✓" } else { "" })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.load_path(path.clone(), window, cx)
                                        }))
                                })
                                .collect()
                        }),
                    )
                    .h(px((folder.files.len() as f32 * 36.0).min(252.0)))
                    .track_scroll(self.files.scroll.clone()),
                );
            }
        }
        let folder_count = self
            .model
            .folder
            .as_ref()
            .map_or(0, |folder| folder.files.len());
        let recent = self.recent_file_candidates();
        if self.model.folder.is_none() && recent.is_empty() {
            menu = menu.child(
                div()
                    .debug_selector(|| "empty-file-switcher".into())
                    .px_3()
                    .py_3()
                    .text_color(color(colors.muted))
                    .child(tr("暂无最近文件。可通过右上角「打开」选择文件或目录。")),
            );
        }
        if !recent.is_empty() {
            menu = menu.child(
                div()
                    .when(self.model.folder.is_some(), |heading| {
                        heading
                            .mt_2()
                            .border_t_1()
                            .border_color(color(colors.border))
                    })
                    .pt_2()
                    .px_3()
                    .text_size(px(11.0))
                    .text_color(color(colors.muted))
                    .child(tr("最近打开")),
            );
            let recent_count = recent.len();
            menu = menu.child(
                uniform_list(
                    "recent-files",
                    recent_count,
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        let colors = &this.model.selected_style().colors;
                        range
                            .map(|index| {
                                let path = recent[index].clone();
                                let name = path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned();
                                let parent = path
                                    .parent()
                                    .map(|parent| parent.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                let selected = this.files.selected == folder_count + index;
                                let active = this.model.document_path.as_ref() == Some(&path);
                                div()
                                    .id(("recent-file", index))
                                    .debug_selector(move || format!("recent-file-{index}"))
                                    .h(px(42.0))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .when(selected, |row| row.bg(color(colors.canvas)))
                                    .hover(|row| row.bg(color(colors.canvas)))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(div().truncate().child(name))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(11.0))
                                                    .text_color(color(colors.muted))
                                                    .child(parent),
                                            ),
                                    )
                                    .child(if active { "✓" } else { "" })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.load_path(path.clone(), window, cx)
                                    }))
                            })
                            .collect()
                    }),
                )
                .h(px((recent_count as f32 * 42.0).min(240.0)))
                .track_scroll(self.files.recent_scroll.clone()),
            );
        }
        menu
    }
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
