//! 桌面左侧对象列表、telescope 行、就地注释/实数编辑。

use super::super::*;
use super::widgets::{dashed_separator, draw_note_area, note_context_menu};

impl Gmk3App {
    /// 4. 左侧：对象列表栏（与 `.gmk` 行一致的 telescope 序列）
    pub(crate) fn draw_object_list(&mut self, ui: &mut egui::Ui) {
        use crate::gmk3_app::telescope::{self, NAME_FONT_SIZE, TELESCOPE_HEIGHT};

        // 文档被替换 / 对象被删除后，清掉失效的实数编辑弹框。
        if self.ui.literal_edit.as_ref().is_some_and(|edit| {
            self.session
                .doc
                .active_monkey()
                .stmt_of(edit.head)
                .is_none()
        }) {
            self.ui.literal_edit = None;
        }

        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(Text::ObjectList.text(self.runtime.lang))
                .size(15.0)
                .strong(),
        );
        ui.add_space(4.0);

        let dark = ui.visuals().dark_mode;
        let lang = self.runtime.lang;
        let item_gap = 5.0;
        let arg_extra = 6.0;
        let avail_h = ui.available_height();

        let mut clicked: Option<ObjectId> = None;
        let mut menu_action: Option<NoteMenuAction> = None;
        let mut commit_note: Option<(NoteTarget, String)> = None;
        let mut literal_commit: Option<(ObjectId, u8, Arg)> = None;

        // 只借用需要的字段：monkey 只读、comment_edit 可写，互不冲突。
        {
            let monkey = self.session.doc.active_monkey();
            let actions = &self.actions;
            let edit = &mut self.ui.comment_edit;
            let literal_edit = &mut self.ui.literal_edit;

            // 整体只做上下滚动；单行超出宽度时自动换行（`horizontal_wrapped`），
            // 避免嵌套横向滚动区抢走竖向拖动。
            egui::ScrollArea::vertical()
                .id_salt("object_list_scroll")
                .max_height(avail_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = item_gap;
                    let n = monkey.len();
                    let mut i = 0;
                    while i < n {
                        let head = monkey.stmts()[i].id;
                        if monkey.stmts()[i].out_index != 0 {
                            i += 1;
                            continue;
                        }
                        let outputs = monkey.group_of(head);
                        let stmt = &monkey.stmts()[i];
                        let notes = stmt.notes.as_deref();
                        let above = notes.and_then(|n| n.above.as_deref());
                        let inline = notes.and_then(|n| n.inline.as_deref());
                        let has_above = above.is_some();
                        let has_inline = inline.is_some();
                        let above_shown = above.is_some()
                            || edit.as_ref().is_some_and(|e| {
                                e.surface == NoteSurface::Objects
                                    && e.target == NoteTarget::Above(head)
                            });
                        let method_name = stmt.method.def().alias(lang);
                        let method_code = stmt.method.def().name;
                        let args = stmt.args.clone();

                        // 构造行上方的独立注释。
                        draw_note_area(
                            ui,
                            NoteSurface::Objects,
                            NoteTarget::Above(head),
                            above,
                            edit,
                            &mut commit_note,
                            dark,
                            lang,
                            None,
                        );
                        if above_shown {
                            dashed_separator(ui);
                        }

                        ui.horizontal_wrapped(|ui| {
                            for oid in &outputs {
                                let spec = Self::telescope_spec(monkey, actions, lang, *oid, dark);
                                let resp = telescope::telescope(ui, &spec);
                                if resp.clicked() {
                                    clicked = Some(*oid);
                                }
                            }
                            let label_color = ui.visuals().text_color();
                            let method_color =
                                crate::gmk3_app::components::colors::method_name_color(dark);
                            let colon = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(":")
                                        .color(label_color)
                                        .size(NAME_FONT_SIZE),
                                )
                                .sense(Sense::click()),
                            );
                            note_context_menu(
                                &colon,
                                head,
                                method_code,
                                has_above,
                                has_inline,
                                lang,
                                &mut menu_action,
                            );
                            let method = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(method_name)
                                        .color(method_color)
                                        .size(NAME_FONT_SIZE),
                                )
                                .sense(Sense::click()),
                            );
                            note_context_menu(
                                &method,
                                head,
                                method_code,
                                has_above,
                                has_inline,
                                lang,
                                &mut menu_action,
                            );
                            ui.add_space(arg_extra);
                            for (slot, arg) in args.iter().enumerate() {
                                match arg {
                                    Arg::Id(aid) => {
                                        let spec =
                                            Self::telescope_spec(monkey, actions, lang, *aid, dark);
                                        let resp = telescope::telescope(ui, &spec);
                                        if resp.clicked() {
                                            clicked = Some(*aid);
                                        }
                                    }
                                    Arg::Lit(_) | Arg::Time => {
                                        let is_time = matches!(arg, Arg::Time);
                                        let resp = match arg {
                                            Arg::Lit(x) => {
                                                value_field::literal_chip(ui, *x, dark, lang)
                                            }
                                            Arg::Time => {
                                                value_field::time_chip(ui, dark, lang, true)
                                            }
                                            _ => unreachable!(),
                                        };
                                        if resp.clicked() {
                                            *literal_edit = Some(LiteralEdit {
                                                head,
                                                slot: slot as u8,
                                                text: if is_time {
                                                    crate::monkey::TIME_SYMBOL.to_owned()
                                                } else if let Arg::Lit(x) = arg {
                                                    value_field::format_literal_edit(*x)
                                                } else {
                                                    String::new()
                                                },
                                                request_focus: true,
                                            });
                                        }
                                        let matches = literal_edit.as_ref().is_some_and(|e| {
                                            e.head == head && e.slot == slot as u8
                                        });
                                        if matches {
                                            let mut open = true;
                                            let mut close = false;
                                            let mut close_requested = false;
                                            let mut commit: Option<Arg> = None;
                                            if let Some(edit) = literal_edit.as_mut() {
                                                egui::Popup::from_response(&resp)
                                                    .close_behavior(
                                                        egui::PopupCloseBehavior::CloseOnClickOutside,
                                                    )
                                                    .open_bool(&mut open)
                                                    .show(|ui| {
                                                        // 完整 f64 最短往返文本最长约 24 字符，弹框按此留宽。
                                                        ui.set_min_width(244.0);
                                                        let response = ui.add(
                                                            egui::TextEdit::singleline(
                                                                &mut edit.text,
                                                            )
                                                            .desired_width(216.0),
                                                        );
                                                        if edit.request_focus {
                                                            response.request_focus();
                                                            edit.request_focus = false;
                                                        }
                                                        let enter = ui.input(|i| {
                                                            i.key_pressed(egui::Key::Enter)
                                                        });
                                                        let esc = ui.input(|i| {
                                                            i.key_pressed(egui::Key::Escape)
                                                        });
                                                        let mut ok = enter;
                                                        let mut cancel = esc;
                                                        if ui
                                                            .button(Text::Confirm.text(lang))
                                                            .clicked()
                                                        {
                                                            ok = true;
                                                        }
                                                        if ui
                                                            .button(Text::Cancel.text(lang))
                                                            .clicked()
                                                        {
                                                            cancel = true;
                                                        }
                                                        if ok {
                                                            if edit.text.trim()
                                                                == crate::monkey::TIME_SYMBOL
                                                            {
                                                                commit = Some(Arg::Time);
                                                            } else {
                                                                match value_field::parse_literal(
                                                                    &edit.text,
                                                                ) {
                                                                    Some(value) => {
                                                                        commit =
                                                                            Some(Arg::Lit(value))
                                                                    }
                                                                    None => {
                                                                        ui.colored_label(
                                                                            ui.visuals()
                                                                                .error_fg_color,
                                                                            Text::ActValueInvalid
                                                                                .text(lang),
                                                                        );
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        if cancel {
                                                            close_requested = true;
                                                        }
                                                    });
                                                if close_requested || commit.is_some() {
                                                    open = false;
                                                }
                                            }
                                            if let Some(value) = commit {
                                                literal_commit =
                                                    Some((head, slot as u8, value));
                                            }
                                            if !open {
                                                close = true;
                                            }
                                            if close {
                                                *literal_edit = None;
                                            }
                                        }
                                    }
                                }
                            }
                            // 行尾留一小块可右键区域，覆盖方法名之外的行内空白。
                            let (_, tail) = ui.allocate_exact_size(
                                egui::vec2(10.0, TELESCOPE_HEIGHT),
                                Sense::click(),
                            );
                            note_context_menu(
                                &tail,
                                head,
                                method_code,
                                has_above,
                                has_inline,
                                lang,
                                &mut menu_action,
                            );
                        });

                        // 行末注释：无论宽度是否足够，都强制换到下一行。
                        draw_note_area(
                            ui,
                            NoteSurface::Objects,
                            NoteTarget::Inline(head),
                            inline,
                            edit,
                            &mut commit_note,
                            dark,
                            lang,
                            None,
                        );

                        ui.separator();
                        i += outputs.len();
                    }

                    // 文档末尾注释。
                    draw_note_area(
                        ui,
                        NoteSurface::Objects,
                        NoteTarget::Tail,
                        monkey.tail_note(),
                        edit,
                        &mut commit_note,
                        dark,
                        lang,
                        None,
                    );
                });
        }

        // 实数编辑在只读借用结束后入队，下一帧解算前写入 IR（不改变几何选中）。
        if let Some((head, slot, value)) = literal_commit {
            self.queue_command(AppCommand::SetLiteral { head, slot, value });
        }

        // 注释提交在只读借用结束后统一写入 IR。
        if let Some((target, text)) = commit_note {
            let before = self.session.doc.clone();
            self.apply_note(target, &text);
            self.record_document_edit(before, "编辑注释");
        }

        if let Some(action) = menu_action {
            // 右键菜单操作前，先提交可能仍在编辑的注释。
            self.flush_comment_edit();
            match action {
                NoteMenuAction::AddAbove(head) => {
                    self.ui.comment_edit = Some(CommentEdit {
                        surface: NoteSurface::Objects,
                        target: NoteTarget::Above(head),
                        buffer: String::new(),
                        request_focus: true,
                    });
                }
                NoteMenuAction::AddInline(head) => {
                    self.ui.comment_edit = Some(CommentEdit {
                        surface: NoteSurface::Objects,
                        target: NoteTarget::Inline(head),
                        buffer: String::new(),
                        request_focus: true,
                    });
                }
                NoteMenuAction::Wiki(method) => {
                    self.open_method_wiki(method);
                }
            }
        }

        if let Some(id) = clicked {
            if self.actions.is_busy() {
                self.queue_command(AppCommand::PickConstructionObject(id));
            } else {
                self.actions.select(id);
            }
        }
    }

    /// 应用实数编辑：不在绘制中直接改参，命令在下一帧解算前调用。
    pub(crate) fn apply_literal_commit(&mut self, head: ObjectId, slot: u8, value: Arg) {
        let before = self.session.doc.clone();
        if let Some(stmt) = self.session.doc.active_monkey().stmt_of(head) {
            let mut args = stmt.args.clone();
            if let Some(arg) = args.get_mut(slot as usize) {
                *arg = value;
            }
            let _ = self.session.doc.active_monkey_mut().set_args(head, args);
        }
        self.record_document_edit(before, "修改参数");
    }

    /// 生成某对象的 telescope 内容（名字 / 类型 / 解算值 / 配色 / 选中态）。
    /// 内置常量无绘图属性，用 `Atom` 配色。
    pub(crate) fn telescope_spec<'a>(
        monkey: &'a Monkey,
        actions: &ActionManager,
        lang: Lang,
        id: ObjectId,
        dark: bool,
    ) -> crate::gmk3_app::telescope::TelescopeSpec<'a> {
        let kind = monkey.kind_of(id).unwrap_or(GeoKind::Dot);
        let view = actions.list_view_state();
        let style = monkey.style_of(id);
        crate::gmk3_app::telescope::TelescopeSpec {
            name: monkey.name_of(id),
            kind,
            object: monkey.value_of(id),
            palette: style.map_or(Palette::Atom, |s| s.color),
            dark,
            lang,
            selected: view.is_highlighted(id),
            dimmed: view.emphasis(id, kind) == Emphasis::Dimmed,
            visible: style.is_none_or(|s| s.visible),
        }
    }

    // ------------------------------------------------------------------
    // 全局快捷键
    // ------------------------------------------------------------------
}
