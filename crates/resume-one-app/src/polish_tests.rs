//! Acceptance of keyboard flows, inspector continuity and field-level errors.
use super::*;
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use std::{cell::RefCell, rc::Rc};

fn setup(cx: &mut TestAppContext) -> (gpui::Entity<ResumeOne>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    cx.update(editor_ui::register);
    cx.update(inline_ui::register);
    cx.update(structure_ui::register);
    let holder = Rc::new(RefCell::new(None));
    let output = holder.clone();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            let mut app = ResumeOne::new(AppModel::load(None).unwrap(), cx);
            app.reduce_motion = true;
            app
        });
        *output.borrow_mut() = Some(view.clone());
        gpui_component::Root::new(view, window, cx)
    });
    cx.simulate_resize(size(px(1440.), px(900.)));
    cx.update(|window, _| {
        window.activate_window();
        window.refresh();
    });
    let view = holder.borrow_mut().take().unwrap();
    (view, cx)
}

#[gpui::test]
fn keyboard_theme_preview_apply_and_cancel_preserve_content(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let before = view.read_with(cx, |app, _| app.model.document.source.clone());
    cx.update(|window, cx| {
        let focus = {
            let app = view.read(cx);
            app.theme_focus_handles
                .borrow()
                .get(&app.model.themes[0].identity)
                .unwrap()
                .clone()
        };
        window.focus(&focus);
    });
    cx.simulate_keystrokes("down");
    cx.update(|_, cx| {
        let app = view.read(cx);
        assert_eq!(app.theme_keyboard_index, 1);
        assert_eq!(app.hovered_theme, Some(1));
        assert_eq!(app.model.selected_theme, 0);
        assert!(app.visual_undo.is_empty());
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let app = view.read(cx);
        assert_eq!(app.model.selected_theme, 1);
        assert_eq!(app.model.document.source, before);
    });
    cx.update(|window, cx| {
        let app = view.read(cx);
        let focus = app
            .theme_focus_handles
            .borrow()
            .get(&app.model.themes[1].identity)
            .unwrap()
            .clone();
        window.focus(&focus);
    });
    cx.simulate_keystrokes("down escape");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let app = view.read(cx);
        assert_eq!(app.model.selected_theme, 1);
        assert_eq!(app.hovered_theme, None);
        assert_eq!(app.model.document.source, before);
    });
    cx.update(|window, cx| {
        let app = view.read(cx);
        let focus = app
            .theme_focus_handles
            .borrow()
            .get(&app.model.themes[1].identity)
            .unwrap()
            .clone();
        window.focus(&focus);
    });
    cx.simulate_keystrokes("down");
    cx.update(|window, cx| window.focus(&view.read(cx).focus));
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(view.read(cx).hovered_theme, None));
}

#[gpui::test]
fn keyboard_source_picker_changes_only_after_confirmation(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.update(|_, cx| {
        view.update(cx, |app, cx| {
            app.online = theme_online::test_support::browser();
            app.online.online = true;
            cx.notify();
        })
    });
    cx.update(|window, cx| window.focus(&view.read(cx).focus));
    let mut reached = false;
    for _ in 0..24 {
        cx.simulate_keystrokes("tab");
        reached = cx.update(|window, cx| view.read(cx).theme_source_focus.is_focused(window));
        if reached {
            break;
        }
    }
    assert!(reached, "source picker reachable with Tab and Enter");
    cx.simulate_keystrokes("enter down");
    cx.update(|_, cx| {
        let app = view.read(cx);
        assert_eq!(app.online.source_index, 0);
        assert_eq!(app.theme_source_highlight, 1);
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let app = view.read(cx);
        assert_eq!(app.online.source_index, 1);
        assert!(!app.online.sources_open);
    });
    cx.simulate_keystrokes("enter up escape");
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).online.source_index, 1);
        assert!(!view.read(cx).online.sources_open);
    });
    cx.simulate_keystrokes("enter tab");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(!view.read(cx).online.sources_open));
}

#[gpui::test]
fn focused_module_reveals_keyboard_actions_and_addition_is_undoable(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let before = view.read_with(cx, |app, _| app.model.document.source.clone());
    let count = view.read_with(cx, |app, _| {
        app.model.document.value["work"].as_array().unwrap().len()
    });
    cx.update(|window, cx| {
        view.update(cx, |app, cx| {
            app.toggle_source(&editor_ui::ToggleSource, window, cx);
        })
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let focus = view
            .read(cx)
            .theme_focus_handles
            .borrow()
            .get("module:work")
            .unwrap()
            .clone();
        window.focus(&focus);
    });
    cx.simulate_keystrokes("tab enter");
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).model.document.value["work"]
                .as_array()
                .unwrap()
                .len(),
            count + 1
        )
    });
    cx.update(|window, cx| window.focus(&view.read(cx).focus));
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-z"
    } else {
        "ctrl-z"
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(view.read(cx).model.document.source, before));
}

#[gpui::test]
fn field_errors_stay_beside_the_input_and_close_preserves_invalid_text(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.update(|window, cx| {
        view.update(cx, |app, cx| {
            app.open_inline("basics".into(), None, window, cx);
        })
    });
    let email = cx.debug_bounds("inline-field-email").unwrap();
    cx.simulate_click(email.center(), Modifiers::none());
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    cx.simulate_input("invalid-email");
    cx.run_until_parked();
    let field = cx.debug_bounds("inline-field-email").unwrap();
    let error = cx.debug_bounds("inline-field-email-error").unwrap();
    assert!(error.top() >= field.bottom());
    assert!(cx.debug_bounds("stale-preview").is_none());
    let outside = cx.debug_bounds("toolbar").unwrap().center();
    cx.simulate_click(outside, Modifiers::none());
    cx.update(|_, cx| {
        let app = view.read(cx);
        assert!(app.inline.form.is_none());
        assert!(
            app.editor
                .as_ref()
                .unwrap()
                .buffer
                .source()
                .contains("invalid-email")
        );
        assert!(!app.structure_enabled());
    });
    let link = cx.debug_bounds("locate-preview-issue").unwrap();
    cx.simulate_click(link.center(), Modifiers::none());
    cx.update(|_, cx| assert!(view.read(cx).source_mode));
}

#[gpui::test]
fn inspector_returns_to_the_same_module_position(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    cx.simulate_resize(size(px(1440.), px(600.)));
    cx.update(|window, cx| {
        view.update(cx, |app, cx| {
            app.selected_item_module = Some("work".into());
            app.module_scroll.set_offset(gpui::point(px(0.), px(-40.)));
            app.show_appearance(window, cx);
        })
    });
    let right = cx.debug_bounds("module-panel").unwrap();
    cx.update(|window, cx| view.update(cx, |app, cx| app.finish_appearance(window, cx)));
    assert_eq!(right, cx.debug_bounds("module-panel").unwrap());
    cx.update(|_, cx| {
        let app = view.read(cx);
        assert_eq!(app.selected_item_module.as_deref(), Some("work"));
        assert_eq!(app.module_scroll.offset().y, px(-40.));
    });
}
