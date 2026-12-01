use std::sync::Arc;

use editor::Editor;
use git::{
    repository::{Branch, MergeOutcome, MergeReview, RepoPath},
    status::FileStatus,
};
use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, PromptLevel,
    WeakEntity, Window,
};
use project::git_store::Repository;
use settings::{InterfaceLanguage, InterfaceLanguageSettings, Settings};
use ui::{Divider, Tooltip, prelude::*};
use util::{ResultExt, paths::PathStyle};
use workspace::{
    ModalView, Toast, Workspace,
    notifications::{NotificationId, NotifyTaskExt},
};

use crate::{
    branch_picker,
    git_panel::{GitPanel, GitStatusEntry},
    staged_diff::StagedDiff,
};
use git_ui_core::MergeBranch;

pub(super) fn open(
    workspace: &mut Workspace,
    action: &MergeBranch,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    load_review(workspace, action.repository.clone(), None, window, cx);
}

#[derive(Clone)]
struct MergeDraft {
    source_name: Option<String>,
    message: String,
    base_commit: String,
    source_commit: String,
}

fn load_review(
    workspace: &mut Workspace,
    repository: Entity<Repository>,
    draft: Option<MergeDraft>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let workspace_handle = workspace.weak_handle();
    let review = repository.update(cx, |repository, _| repository.merge_review());
    window
        .spawn(cx, {
            let workspace = workspace_handle.clone();
            async move |cx| {
                let review = review.await??;
                workspace.update_in(cx, |workspace, window, cx| {
                    if let Some(review) = review {
                        workspace.dismiss_toast(&NotificationId::unique::<MergeDraft>(), cx);
                        let draft = draft.filter(|draft| {
                            draft.base_commit == review.base_commit
                                && draft.source_commit == review.source_commit
                        });
                        let (source_name, message) = draft
                            .map(|draft| (draft.source_name, Some(draft.message)))
                            .unwrap_or_default();
                        show_review(
                            workspace,
                            repository,
                            review,
                            source_name,
                            message,
                            window,
                            cx,
                        );
                    } else if draft.is_none() {
                        select_branch(workspace, repository, window, cx);
                    } else {
                        let language = InterfaceLanguageSettings::get_global(cx).0;
                        workspace.show_toast(
                            Toast::new(
                                NotificationId::unique::<MergeBranch>(),
                                language.text("No merge in progress.", "没有正在进行的合并。"),
                            )
                            .autohide(),
                            cx,
                        );
                    }
                })?;
                anyhow::Ok(())
            }
        })
        .detach_and_notify_err(workspace_handle, window, cx);
}

fn select_branch(
    workspace: &mut Workspace,
    repository: Entity<Repository>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let language = InterfaceLanguageSettings::get_global(cx).0;
    let repo = repository.read(cx);
    let conflicts: Vec<_> = repo
        .status()
        .filter(|entry| entry.status.is_conflicted())
        .map(|entry| entry.repo_path)
        .collect();
    if !conflicts.is_empty() {
        let file_count = conflicts.len();
        let message = match language {
            InterfaceLanguage::English => format!("Unresolved conflicts: {file_count} file(s)."),
            InterfaceLanguage::SimplifiedChinese => format!("有 {file_count} 个文件的冲突待解决。"),
        };
        workspace.show_toast(
            Toast::new(NotificationId::unique::<MergeBranch>(), message).autohide(),
            cx,
        );
        open_conflicts(workspace, &repository, &conflicts, window, cx);
        return;
    }

    let Some(target) = repo
        .branch
        .clone()
        .filter(|branch| branch.ref_name.starts_with("refs/heads/"))
    else {
        workspace.show_toast(
            Toast::new(
                NotificationId::unique::<MergeBranch>(),
                language.text(
                    "Check out a local branch before merging.",
                    "请先切换到本地分支，再执行合并。",
                ),
            ),
            cx,
        );
        return;
    };
    if !repo.is_trusted() {
        workspace.show_toast(
            Toast::new(
                NotificationId::unique::<MergeBranch>(),
                language.text(
                    "Trust this worktree before merging branches.",
                    "请先将此工作树设为受信任，再合并分支。",
                ),
            ),
            cx,
        );
        return;
    }
    let working_directory = repo.work_directory_abs_path.clone();
    let workspace_handle = workspace.weak_handle();
    let on_select = Arc::new({
        let workspace = workspace_handle.clone();
        let repository = repository.clone();
        move |source: Branch, window: &mut Window, cx: &mut App| {
            let language = InterfaceLanguageSettings::get_global(cx).0;
            if source.ref_name == target.ref_name {
                workspace
                    .update(cx, |workspace, cx| {
                        workspace.show_toast(
                            Toast::new(
                                NotificationId::unique::<MergeBranch>(),
                                language.text(
                                    "Select a branch other than the current branch.",
                                    "请选择当前分支以外的分支。",
                                ),
                            ),
                            cx,
                        );
                    })
                    .ok();
                return;
            }
            let branches = format!("{} into {}", source.name(), target.name());
            let question = match language {
                InterfaceLanguage::English => format!("Merge {branches}?"),
                InterfaceLanguage::SimplifiedChinese => {
                    format!("将 {} 合并到 {}？", source.name(), target.name())
                }
            };
            let detail = format!(
                "{}\n\n{}",
                working_directory.display(),
                language.text(
                    "Review the result before creating a merge commit.",
                    "先检查合并结果，再创建合并提交。",
                )
            );
            let answer = window.prompt(
                PromptLevel::Info,
                &question,
                Some(&detail),
                &[
                    language.text("Merge", "合并"),
                    language.text("Cancel", "取消"),
                ],
                cx,
            );
            let workspace = workspace.clone();
            let repository = repository.clone();
            let expected_head = target.ref_name.clone();
            let source_name = source.name().to_owned();
            window
                .spawn(cx, {
                    let workspace = workspace.clone();
                    async move |cx| {
                        if answer.await != Ok(0) {
                            return Ok(());
                        }
                        workspace.read_with(cx, |workspace, cx| {
                            ensure_no_unsaved_changes(workspace, &repository, cx)
                        })??;
                        let outcome = repository
                            .update(cx, |repo, _| {
                                repo.merge_branch(source.ref_name, expected_head)
                            })
                            .await??;
                        workspace.update_in(cx, |workspace, window, cx| match outcome {
                            MergeOutcome::UpToDate => show_up_to_date(window, cx),
                            MergeOutcome::Review(review) => show_review(
                                workspace,
                                repository,
                                review,
                                Some(source_name),
                                None,
                                window,
                                cx,
                            ),
                        })?;
                        anyhow::Ok(())
                    }
                })
                .detach_and_notify_err(workspace, window, cx);
        }
    });
    workspace.toggle_modal(window, cx, |window, cx| {
        branch_picker::select_modal(
            workspace_handle,
            Some(repository),
            None,
            on_select,
            window,
            cx,
        )
    });
}

fn ensure_no_unsaved_changes(
    workspace: &Workspace,
    repository: &Entity<Repository>,
    cx: &App,
) -> anyhow::Result<()> {
    let repo = repository.read(cx);
    anyhow::ensure!(
        !workspace
            .project()
            .read(cx)
            .dirty_buffers(cx)
            .any(|path| repo.project_path_to_repo_path(&path, cx).is_some()),
        "{}",
        InterfaceLanguageSettings::get_global(cx).0.text(
            "Save changes in this repository before continuing.",
            "请先保存此仓库中的文件，再继续。",
        ),
    );
    Ok(())
}

fn show_up_to_date(window: &mut Window, cx: &mut Context<Workspace>) {
    let language = InterfaceLanguageSettings::get_global(cx).0;
    let answer = window.prompt(
        PromptLevel::Info,
        language.text("Merge Results", "合并结果"),
        Some(language.text(
            "Already up to date. No files changed.",
            "分支已包含来源改动，没有变更文件。",
        )),
        &[language.text("Close", "关闭")],
        cx,
    );
    cx.spawn(async move |_, _| {
        answer.await.ok();
    })
    .detach();
}

fn show_review(
    workspace: &mut Workspace,
    repository: Entity<Repository>,
    review: MergeReview,
    source_name: Option<String>,
    message: Option<String>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let workspace_handle = workspace.weak_handle();
    workspace.toggle_modal(window, cx, |window, cx| {
        MergeResults::new(
            workspace_handle,
            repository,
            review,
            source_name,
            message,
            window,
            cx,
        )
    });
}

struct MergeResults {
    workspace: WeakEntity<Workspace>,
    repository: Entity<Repository>,
    review: MergeReview,
    source_name: Option<String>,
    message: Entity<Editor>,
    focus: FocusHandle,
}

impl MergeResults {
    fn new(
        workspace: WeakEntity<Workspace>,
        repository: Entity<Repository>,
        review: MergeReview,
        source_name: Option<String>,
        message: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let source = source_name
            .as_deref()
            .unwrap_or_else(|| abbreviated_commit(&review.source_commit));
        let message =
            message.unwrap_or_else(|| format!("Merge {source} into {}", target_name(&review)));
        let message = cx.new(|cx| {
            let mut editor = Editor::single_line(window, cx);
            editor.set_text(message, window, cx);
            editor
        });
        cx.subscribe(&message, |_, _, _: &editor::EditorEvent, cx| cx.notify())
            .detach();
        Self {
            workspace,
            repository,
            review,
            source_name,
            message,
            focus: cx.focus_handle(),
        }
    }

    fn open_file(
        &self,
        path: RepoPath,
        status: FileStatus,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(DismissEvent);
        let repository = self.repository.clone();
        let workspace = self.workspace.clone();
        let draft = MergeDraft {
            source_name: self.source_name.clone(),
            message: self.message.read(cx).text(cx),
            base_commit: self.review.base_commit.clone(),
            source_commit: self.review.source_commit.clone(),
        };
        window.defer(cx, move |window, cx| {
            let workspace_handle = workspace.clone();
            workspace
                .update(cx, |workspace, cx| {
                    if status.is_conflicted() {
                        open_conflicts(workspace, &repository, &[path], window, cx);
                    } else if status.staging().has_staged() {
                        repository.update(cx, |repo, cx| repo.set_as_active_repository(cx));
                        StagedDiff::deploy_at(
                            workspace,
                            Some(GitStatusEntry {
                                repo_path: path,
                                status,
                                staging: status.staging(),
                                diff_stat: None,
                            }),
                            window,
                            cx,
                        );
                    } else {
                        repository.update(cx, |repo, cx| repo.set_as_active_repository(cx));
                        workspace.open_panel::<GitPanel>(window, cx);
                        if let Some(panel) = workspace.panel::<GitPanel>(cx) {
                            panel.update(cx, |panel, cx| panel.enter_uncommitted_mode(window, cx));
                        }
                    }
                    let language = InterfaceLanguageSettings::get_global(cx).0;
                    let toast_id = NotificationId::unique::<MergeDraft>();
                    workspace.show_toast(
                        Toast::new(
                            toast_id.clone(),
                            language.text("Merge in progress", "合并进行中"),
                        )
                        .on_click(
                            language.text("Back to Merge Results", "返回合并结果"),
                            move |window, cx| {
                                workspace_handle
                                    .update(cx, |workspace, cx| {
                                        workspace.dismiss_toast(&toast_id, cx);
                                        load_review(
                                            workspace,
                                            repository.clone(),
                                            Some(draft.clone()),
                                            window,
                                            cx,
                                        );
                                    })
                                    .log_err();
                            },
                        ),
                        cx,
                    );
                })
                .log_err();
        });
    }

    fn commit(&self, push: bool, window: &mut Window, cx: &mut Context<Self>) {
        let message: SharedString = self.message.read(cx).text(cx).trim().to_owned().into();
        if message.is_empty() || !self.can_commit() {
            return;
        }
        cx.emit(DismissEvent);
        let repository = self.repository.clone();
        let review = self.review.clone();
        let workspace = self.workspace.clone();
        window.defer(cx, move |window, cx| {
            window
                .spawn(cx, {
                    let workspace = workspace.clone();
                    async move |cx| {
                        let commit = workspace.update_in(cx, |workspace, window, cx| {
                            ensure_no_unsaved_changes(workspace, &repository, cx)?;
                            let panel = workspace
                                .panel::<GitPanel>(cx)
                                .ok_or_else(|| anyhow::anyhow!("Git panel is not available"))?;
                            let askpass = panel.update(cx, |panel, cx| {
                                panel.askpass_delegate("git commit", window, cx)
                            });
                            anyhow::Ok(repository.update(cx, |repo, _| {
                                repo.commit_merge(review.clone(), message, askpass)
                            }))
                        })??;
                        commit.await??;
                        workspace.update_in(cx, |workspace, window, cx| {
                            let language = InterfaceLanguageSettings::get_global(cx).0;
                            workspace.show_toast(
                                Toast::new(
                                    NotificationId::unique::<MergeBranch>(),
                                    language.text("Merge committed.", "合并已提交。"),
                                )
                                .autohide(),
                                cx,
                            );
                            if push {
                                if let Some(panel) = workspace.panel::<GitPanel>(cx) {
                                    panel.update(cx, |panel, cx| {
                                        panel.push_merge(repository, review.target_ref, window, cx);
                                    });
                                }
                            }
                        })?;
                        anyhow::Ok(())
                    }
                })
                .detach_and_notify_err(workspace, window, cx);
        });
    }

    fn can_commit(&self) -> bool {
        self.review.index_tree.is_some()
            && self
                .review
                .files
                .iter()
                .all(|(_, status)| !status.staging().has_unstaged())
    }
}

impl Focusable for MergeResults {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EventEmitter<DismissEvent> for MergeResults {}
impl ModalView for MergeResults {}

impl Render for MergeResults {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = InterfaceLanguageSettings::get_global(cx).0;
        let conflicts = self
            .review
            .files
            .iter()
            .filter(|(_, status)| status.is_conflicted())
            .count();
        let file_count = self.review.files.len();
        let source = self
            .source_name
            .as_deref()
            .unwrap_or_else(|| abbreviated_commit(&self.review.source_commit));
        let summary = match language {
            InterfaceLanguage::English => format!("{file_count} changed · {conflicts} conflicts"),
            InterfaceLanguage::SimplifiedChinese => {
                format!("{file_count} 个变更文件 · {conflicts} 个冲突")
            }
        };
        let can_commit = self.can_commit() && !self.message.read(cx).text(cx).trim().is_empty();
        let status_text = if conflicts > 0 {
            language.text("Unresolved conflicts", "有冲突未解决")
        } else if !self.can_commit() {
            language.text("Unstaged changes", "有改动未暂存")
        } else {
            language.text("Ready to commit", "可以提交")
        };

        v_flex()
            .id("merge-results")
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &menu::Cancel, _, cx| cx.emit(DismissEvent)))
            .elevation_2(cx)
            .w(rems(44.))
            .max_w((window.viewport_size().width - px(32.)).max(px(0.)))
            .p_3()
            .gap_2()
            .child(
                Headline::new(language.text("Merge Results", "合并结果"))
                    .size(HeadlineSize::XSmall),
            )
            .child(Label::new(format!("{source} → {}", target_name(&self.review))).truncate())
            .child(
                h_flex()
                    .gap_2()
                    .justify_between()
                    .child(
                        Label::new(summary)
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    )
                    .child(Label::new(status_text).size(LabelSize::Small).color(
                        if self.can_commit() {
                            Color::Muted
                        } else {
                            Color::Warning
                        },
                    )),
            )
            .child(Divider::horizontal())
            .child(
                v_flex()
                    .id("merge-files")
                    .overflow_y_scroll()
                    .max_h((window.viewport_size().height * 0.43).min(px(380.)))
                    .when(file_count == 0, |list| {
                        list.child(
                            Label::new(language.text("No file differences", "没有文件差异"))
                                .color(Color::Muted),
                        )
                    })
                    .children(
                        self.review
                            .files
                            .iter()
                            .filter(|(_, status)| status.is_conflicted())
                            .chain(
                                self.review
                                    .files
                                    .iter()
                                    .filter(|(_, status)| !status.is_conflicted()),
                            )
                            .enumerate()
                            .map(|(index, (path, status))| {
                                let display_path: SharedString =
                                    path.display(PathStyle::local()).to_string().into();
                                let path = path.clone();
                                let status = *status;
                                let label = if status.is_conflicted() {
                                    language.text("Resolve Conflict", "解决冲突")
                                } else if status.staging().has_staged() {
                                    language.text("View Diff", "查看差异")
                                } else {
                                    language.text("Open Git Panel", "打开 Git 面板")
                                };
                                h_flex()
                                    .gap_2()
                                    .justify_between()
                                    .py_0p5()
                                    .child(crate::git_status_icon(status))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                Label::new(display_path.clone())
                                                    .single_line()
                                                    .truncate(),
                                            )
                                            .id(("merge-path", index))
                                            .tooltip(Tooltip::text(display_path)),
                                    )
                                    .child(
                                        Button::new(("merge-file", index), label)
                                            .tab_index(0isize)
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_file(path.clone(), status, window, cx);
                                            })),
                                    )
                            }),
                    ),
            )
            .child(Divider::horizontal())
            .when(self.can_commit(), |modal| {
                modal
                    .child(
                        Label::new(language.text("Commit message", "提交说明"))
                            .size(LabelSize::Small),
                    )
                    .child(self.message.clone())
            })
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("merge-later", language.text("Close", "关闭"))
                            .tab_index(0isize)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .child(
                        Button::new("merge-commit", language.text("Commit", "提交"))
                            .style(ButtonStyle::Outlined)
                            .tab_index(0isize)
                            .disabled(!can_commit)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.commit(false, window, cx)),
                            ),
                    )
                    .child(
                        Button::new(
                            "merge-commit-push",
                            language.text("Commit and Push", "提交并推送"),
                        )
                        .style(ButtonStyle::Filled)
                        .tab_index(0isize)
                        .disabled(!can_commit)
                        .on_click(cx.listener(|this, _, window, cx| this.commit(true, window, cx))),
                    ),
            )
    }
}

fn target_name(review: &MergeReview) -> &str {
    review
        .target_ref
        .strip_prefix("refs/heads/")
        .unwrap_or(&review.target_ref)
}

fn abbreviated_commit(commit: &str) -> &str {
    commit.get(..8).unwrap_or(commit)
}

fn open_conflicts(
    workspace: &mut Workspace,
    repository: &Entity<Repository>,
    conflicts: &[RepoPath],
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    repository.update(cx, |repo, cx| repo.set_as_active_repository(cx));
    workspace.open_panel::<GitPanel>(window, cx);
    if let Some(panel) = workspace.panel::<GitPanel>(cx) {
        panel.update(cx, |panel, cx| panel.enter_uncommitted_mode(window, cx));
    }
    if let Some(path) = conflicts
        .iter()
        .filter_map(|path| repository.read(cx).repo_path_to_project_path(path, cx))
        .find(|path| {
            workspace
                .project()
                .read(cx)
                .entry_for_path(path, cx)
                .is_some_and(|entry| entry.is_file())
        })
    {
        workspace
            .open_path(path, None, true, window, cx)
            .detach_and_notify_err(workspace.weak_handle(), window, cx);
    }
}
