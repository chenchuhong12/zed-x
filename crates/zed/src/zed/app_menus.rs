use collab_ui::collab_panel;
use gpui::{App, Menu, MenuItem, OsAction};
use project::DisableAiSettings;
use release_channel::ReleaseChannel;
use settings::{InterfaceLanguage, InterfaceLanguageSettings, Settings};
use terminal_view::terminal_panel;
use zed_actions::{Quit, assistant, debug_panel, dev, git_panel, project_panel};

pub fn app_menus(cx: &mut App) -> Vec<Menu> {
    let language = InterfaceLanguageSettings::get_global(cx).0;
    let mut view_items = vec![
        MenuItem::action(
            "Zoom In",
            zed_actions::IncreaseBufferFontSize { persist: false },
        ),
        MenuItem::action(
            "Zoom Out",
            zed_actions::DecreaseBufferFontSize { persist: false },
        ),
        MenuItem::action(
            "Reset Zoom",
            zed_actions::ResetBufferFontSize { persist: false },
        ),
        MenuItem::action(
            "Reset All Zoom",
            zed_actions::ResetAllZoom { persist: false },
        ),
        MenuItem::separator(),
        MenuItem::action("Toggle Left Dock", workspace::ToggleLeftDock),
        MenuItem::action("Toggle Right Dock", workspace::ToggleRightDock),
        MenuItem::action("Toggle Bottom Dock", workspace::ToggleBottomDock),
        MenuItem::action("Toggle All Docks", workspace::ToggleAllDocks),
        MenuItem::submenu(Menu {
            name: "Editor Layout".into(),
            disabled: false,
            items: vec![
                MenuItem::action("Split Up", workspace::SplitUp::default()),
                MenuItem::action("Split Down", workspace::SplitDown::default()),
                MenuItem::action("Split Left", workspace::SplitLeft::default()),
                MenuItem::action("Split Right", workspace::SplitRight::default()),
            ],
        }),
        MenuItem::separator(),
        MenuItem::action("Project Panel", project_panel::ToggleFocus),
        MenuItem::action("Outline Panel", outline_panel::ToggleFocus),
        MenuItem::action("Collab Panel", collab_panel::ToggleFocus),
        MenuItem::action("Terminal Panel", terminal_panel::Toggle),
        MenuItem::action("Debugger Panel", debug_panel::ToggleFocus),
    ];

    if !DisableAiSettings::get_global(cx).disable_ai {
        view_items.push(MenuItem::action("Agent Panel", assistant::ToggleFocus));
    }

    view_items.extend([
        MenuItem::action("Git Panel", git_panel::ToggleFocus),
        MenuItem::separator(),
        MenuItem::action("Diagnostics", diagnostics::Deploy),
        MenuItem::separator(),
    ]);

    if ReleaseChannel::try_global(cx) == Some(ReleaseChannel::Dev) {
        view_items.push(MenuItem::action(
            "Toggle GPUI Inspector",
            dev::ToggleInspector,
        ));
        view_items.push(MenuItem::separator());
    }

    let mut menus = vec![
        Menu {
            name: "zed-x".into(),
            disabled: false,
            items: vec![
                MenuItem::action("About zed-x", zed_actions::About),
                MenuItem::action("Check for Updates", auto_update::Check),
                MenuItem::separator(),
                MenuItem::submenu(Menu::new("Settings").items([
                    MenuItem::action("Open Settings", zed_actions::OpenSettings),
                    MenuItem::action("Open Settings File", super::OpenSettingsFile),
                    MenuItem::action("Open Project Settings", zed_actions::OpenProjectSettings),
                    MenuItem::action("Open Project Settings File", super::OpenProjectSettingsFile),
                    MenuItem::action("Open Default Settings", super::OpenDefaultSettings),
                    MenuItem::separator(),
                    MenuItem::action("Open Keymap", zed_actions::OpenKeymap),
                    MenuItem::action("Open Keymap File", zed_actions::OpenKeymapFile),
                    MenuItem::action("Open Default Key Bindings", zed_actions::OpenDefaultKeymap),
                    MenuItem::separator(),
                    MenuItem::action(
                        "Select Theme...",
                        zed_actions::theme_selector::Toggle::default(),
                    ),
                    MenuItem::action(
                        "Select Icon Theme...",
                        zed_actions::icon_theme_selector::Toggle::default(),
                    ),
                ])),
                MenuItem::separator(),
                #[cfg(target_os = "macos")]
                MenuItem::os_submenu("Services", gpui::SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action("Extensions", zed_actions::Extensions::default()),
                #[cfg(not(target_os = "windows"))]
                MenuItem::action("Install CLI", install_cli::InstallCliBinary),
                MenuItem::separator(),
                #[cfg(target_os = "macos")]
                MenuItem::action("Hide Zed", super::Hide),
                #[cfg(target_os = "macos")]
                MenuItem::action("Hide Others", super::HideOthers),
                #[cfg(target_os = "macos")]
                MenuItem::action("Show All", super::ShowAll),
                MenuItem::separator(),
                MenuItem::action("Quit Zed", Quit),
            ],
        },
        Menu {
            name: "File".into(),
            disabled: false,
            items: vec![
                MenuItem::action("New", workspace::NewFile),
                MenuItem::action("New Window", workspace::NewWindow),
                MenuItem::separator(),
                #[cfg(not(target_os = "macos"))]
                MenuItem::action("Open File...", workspace::OpenFiles),
                MenuItem::action(
                    if cfg!(not(target_os = "macos")) {
                        "Open Folder..."
                    } else {
                        "Open…"
                    },
                    workspace::Open::default(),
                ),
                MenuItem::action("Open Recent…", zed_actions::OpenRecent::default()),
                MenuItem::action("Open Remote…", zed_actions::OpenRemote::default()),
                MenuItem::separator(),
                MenuItem::action("Add Folder to Project…", workspace::AddFolderToProject),
                MenuItem::separator(),
                MenuItem::action("Save", workspace::Save { save_intent: None }),
                MenuItem::action("Save As…", workspace::SaveAs),
                MenuItem::action("Save All", workspace::SaveAll { save_intent: None }),
                MenuItem::separator(),
                MenuItem::action(
                    "Close Editor",
                    workspace::CloseActiveItem {
                        save_intent: None,
                        close_pinned: true,
                    },
                ),
                MenuItem::action("Close Project", workspace::CloseProject),
                MenuItem::action("Close Window", workspace::CloseWindow),
            ],
        },
        Menu {
            name: "Edit".into(),
            disabled: false,
            items: vec![
                MenuItem::os_action("Undo", editor::actions::Undo, OsAction::Undo),
                MenuItem::os_action("Redo", editor::actions::Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cut", editor::actions::Cut, OsAction::Cut),
                MenuItem::os_action("Copy", editor::actions::Copy, OsAction::Copy),
                MenuItem::action("Copy and Trim", editor::actions::CopyAndTrim),
                MenuItem::os_action("Paste", editor::actions::Paste, OsAction::Paste),
                MenuItem::separator(),
                MenuItem::action("Find", search::buffer_search::Deploy::find()),
                MenuItem::action("Find in Project", workspace::DeploySearch::default()),
                MenuItem::separator(),
                MenuItem::action(
                    "Toggle Line Comment",
                    editor::actions::ToggleComments::default(),
                ),
            ],
        },
        Menu {
            name: "Selection".into(),
            disabled: false,
            items: vec![
                MenuItem::os_action(
                    "Select All",
                    editor::actions::SelectAll,
                    OsAction::SelectAll,
                ),
                MenuItem::action("Expand Selection", editor::actions::SelectLargerSyntaxNode),
                MenuItem::action("Shrink Selection", editor::actions::SelectSmallerSyntaxNode),
                MenuItem::action("Select Next Sibling", editor::actions::SelectNextSyntaxNode),
                MenuItem::action(
                    "Select Previous Sibling",
                    editor::actions::SelectPreviousSyntaxNode,
                ),
                MenuItem::separator(),
                MenuItem::action(
                    "Add Cursor Above",
                    editor::actions::AddSelectionAbove {
                        skip_soft_wrap: true,
                    },
                ),
                MenuItem::action(
                    "Add Cursor Below",
                    editor::actions::AddSelectionBelow {
                        skip_soft_wrap: true,
                    },
                ),
                MenuItem::action(
                    "Select Next Occurrence",
                    editor::actions::SelectNext {
                        replace_newest: false,
                    },
                ),
                MenuItem::action(
                    "Select Previous Occurrence",
                    editor::actions::SelectPrevious {
                        replace_newest: false,
                    },
                ),
                MenuItem::action("Select All Occurrences", editor::actions::SelectAllMatches),
                MenuItem::separator(),
                MenuItem::action("Move Line Up", editor::actions::MoveLineUp),
                MenuItem::action("Move Line Down", editor::actions::MoveLineDown),
                MenuItem::action("Duplicate Selection", editor::actions::DuplicateLineDown),
            ],
        },
        Menu {
            name: "View".into(),
            disabled: false,
            items: view_items,
        },
        Menu {
            name: "Go".into(),
            disabled: false,
            items: vec![
                MenuItem::action("Back", workspace::GoBack),
                MenuItem::action("Forward", workspace::GoForward),
                MenuItem::separator(),
                MenuItem::action("Command Palette...", zed_actions::command_palette::Toggle),
                MenuItem::separator(),
                MenuItem::action("Go to File...", workspace::ToggleFileFinder::default()),
                // MenuItem::action("Go to Symbol in Project", project_symbols::Toggle),
                MenuItem::action(
                    "Go to Symbol in Editor...",
                    zed_actions::outline::ToggleOutline,
                ),
                MenuItem::action("Go to Line/Column...", editor::actions::ToggleGoToLine),
                MenuItem::separator(),
                MenuItem::action(
                    "Go to Definition",
                    editor::actions::GoToDefinition::default(),
                ),
                MenuItem::action(
                    "Go to Declaration",
                    editor::actions::GoToDeclaration::default(),
                ),
                MenuItem::action(
                    "Go to Type Definition",
                    editor::actions::GoToTypeDefinition::default(),
                ),
                MenuItem::action(
                    "Find All References",
                    editor::actions::FindAllReferences::default(),
                ),
                MenuItem::action("Show Incoming Calls", call_hierarchy::ShowIncomingCalls),
                MenuItem::action("Show Outgoing Calls", call_hierarchy::ShowOutgoingCalls),
                MenuItem::separator(),
                MenuItem::action("Next Problem", editor::actions::GoToDiagnostic::default()),
                MenuItem::action(
                    "Previous Problem",
                    editor::actions::GoToPreviousDiagnostic::default(),
                ),
            ],
        },
        Menu {
            name: "Run".into(),
            disabled: false,
            items: vec![
                MenuItem::action(
                    "Spawn Task",
                    zed_actions::Spawn::ViaModal {
                        reveal_target: None,
                    },
                ),
                MenuItem::action("Start Debugger", debugger_ui::Start),
                MenuItem::separator(),
                MenuItem::action("Edit tasks.json…", zed_actions::OpenProjectTasks),
                MenuItem::action("Edit debug.json…", zed_actions::OpenProjectDebugTasks),
                MenuItem::separator(),
                MenuItem::action("Continue", debugger_ui::Continue),
                MenuItem::action("Step Over", debugger_ui::StepOver),
                MenuItem::action("Step Into", debugger_ui::StepInto),
                MenuItem::action("Step Out", debugger_ui::StepOut),
                MenuItem::separator(),
                MenuItem::action("Toggle Breakpoint", editor::actions::ToggleBreakpoint),
                MenuItem::action("Edit Breakpoint", editor::actions::EditLogBreakpoint),
                MenuItem::action("Clear All Breakpoints", debugger_ui::ClearAllBreakpoints),
            ],
        },
        Menu {
            name: "Window".into(),
            disabled: false,
            items: vec![
                MenuItem::action("Minimize", super::Minimize),
                MenuItem::action("Zoom", super::Zoom),
                MenuItem::separator(),
            ],
        },
        Menu {
            name: "Help".into(),
            disabled: false,
            items: vec![
                MenuItem::action(
                    "View Release Notes Locally",
                    auto_update_ui::ViewReleaseNotesLocally,
                ),
                MenuItem::action("View Telemetry", zed_actions::OpenTelemetryLog),
                MenuItem::action("View Dependency Licenses", zed_actions::OpenLicenses),
                MenuItem::action("Show Welcome", onboarding::ShowWelcome),
                MenuItem::separator(),
                MenuItem::action("File Bug Report...", zed_actions::feedback::FileBugReport),
                MenuItem::action("Request Feature...", zed_actions::feedback::RequestFeature),
                MenuItem::action("Email Us...", zed_actions::feedback::EmailZed),
                MenuItem::separator(),
                MenuItem::action(
                    "Documentation",
                    super::OpenBrowser {
                        url: "https://zed.dev/docs".into(),
                    },
                ),
                MenuItem::action("Zed Repository", feedback::OpenZedRepo),
                MenuItem::action(
                    "Zed Twitter",
                    super::OpenBrowser {
                        url: "https://twitter.com/zeddotdev".into(),
                    },
                ),
                MenuItem::action(
                    "Join the Team",
                    super::OpenBrowser {
                        url: "https://zed.dev/jobs".into(),
                    },
                ),
            ],
        },
    ];

    if language == InterfaceLanguage::SimplifiedChinese {
        for menu in &mut menus {
            localize_menu(menu);
        }
    }
    menus
}

fn localize_menu(menu: &mut Menu) {
    if !cfg!(target_os = "macos") || menu.name != "Window" {
        if let Some(name) = chinese_menu_label(&menu.name) {
            menu.name = name.into();
        }
    }
    for item in &mut menu.items {
        match item {
            MenuItem::Submenu(menu) => localize_menu(menu),
            MenuItem::Action { name, .. } | MenuItem::SystemMenu(gpui::OsMenu { name, .. }) => {
                if let Some(label) = chinese_menu_label(name) {
                    *name = label.into();
                }
            }
            MenuItem::Separator => {}
        }
    }
}

fn chinese_menu_label(label: &str) -> Option<&'static str> {
    Some(match label {
        "About zed-x" => "关于 zed-x",
        "Check for Updates" => "检查更新",
        "Settings" => "设置",
        "Open Settings" => "打开设置",
        "Open Settings File" => "打开设置文件",
        "Open Project Settings" => "打开项目设置",
        "Open Project Settings File" => "打开项目设置文件",
        "Open Default Settings" => "打开默认设置",
        "Open Keymap" => "打开快捷键设置",
        "Open Keymap File" => "打开快捷键文件",
        "Open Default Key Bindings" => "打开默认快捷键",
        "Select Theme..." => "选择主题…",
        "Select Icon Theme..." => "选择图标主题…",
        "Services" => "服务",
        "Extensions" => "扩展",
        "Install CLI" => "安装命令行工具",
        "Hide Zed" => "隐藏 Zed",
        "Hide Others" => "隐藏其他应用",
        "Show All" => "显示全部应用",
        "Quit Zed" => "退出 Zed",
        "File" => "文件",
        "New" => "新建文件",
        "New Window" => "新建窗口",
        "Open File..." => "打开文件…",
        "Open Folder..." => "打开文件夹…",
        "Open…" => "打开…",
        "Open Recent…" => "打开最近项目…",
        "Open Remote…" => "打开远程项目…",
        "Add Folder to Project…" => "将文件夹添加到项目…",
        "Save" => "保存",
        "Save As…" => "另存为…",
        "Save All" => "全部保存",
        "Close Editor" => "关闭编辑器",
        "Close Project" => "关闭项目",
        "Close Window" => "关闭窗口",
        "Edit" => "编辑",
        "Undo" => "撤销",
        "Redo" => "重做",
        "Cut" => "剪切",
        "Copy" => "复制",
        "Copy and Trim" => "复制并去除首尾空白",
        "Paste" => "粘贴",
        "Find" => "查找",
        "Find in Project" => "在项目中查找",
        "Toggle Line Comment" => "切换行注释",
        "Selection" => "选择",
        "Select All" => "全选",
        "Expand Selection" => "扩大选区",
        "Shrink Selection" => "缩小选区",
        "Select Next Sibling" => "选择下一个同级节点",
        "Select Previous Sibling" => "选择上一个同级节点",
        "Add Cursor Above" => "在上方添加光标",
        "Add Cursor Below" => "在下方添加光标",
        "Select Next Occurrence" => "选择下一个匹配项",
        "Select Previous Occurrence" => "选择上一个匹配项",
        "Select All Occurrences" => "选择所有匹配项",
        "Move Line Up" => "上移当前行",
        "Move Line Down" => "下移当前行",
        "Duplicate Selection" => "复制选区到下一行",
        "View" => "视图",
        "Zoom In" => "放大",
        "Zoom Out" => "缩小",
        "Reset Zoom" => "重置缩放",
        "Reset All Zoom" => "重置所有缩放",
        "Toggle Left Dock" => "切换左侧栏",
        "Toggle Right Dock" => "切换右侧栏",
        "Toggle Bottom Dock" => "切换底部栏",
        "Toggle All Docks" => "切换所有侧栏",
        "Editor Layout" => "编辑器布局",
        "Split Up" => "向上拆分",
        "Split Down" => "向下拆分",
        "Split Left" => "向左拆分",
        "Split Right" => "向右拆分",
        "Project Panel" => "项目面板",
        "Outline Panel" => "大纲面板",
        "Collab Panel" => "协作面板",
        "Terminal Panel" => "终端面板",
        "Debugger Panel" => "调试面板",
        "Agent Panel" => "智能助手面板",
        "Git Panel" => "Git 面板",
        "Diagnostics" => "诊断",
        "Toggle GPUI Inspector" => "切换 GPUI 检查器",
        "Go" => "转到",
        "Back" => "后退",
        "Forward" => "前进",
        "Command Palette..." => "命令面板…",
        "Go to File..." => "转到文件…",
        "Go to Symbol in Editor..." => "转到编辑器中的符号…",
        "Go to Line/Column..." => "转到行或列…",
        "Go to Definition" => "转到定义",
        "Go to Declaration" => "转到声明",
        "Go to Type Definition" => "转到类型定义",
        "Find All References" => "查找所有引用",
        "Show Incoming Calls" => "查看调用方",
        "Show Outgoing Calls" => "查看被调用方",
        "Next Problem" => "下一个问题",
        "Previous Problem" => "上一个问题",
        "Run" => "运行",
        "Spawn Task" => "运行任务",
        "Start Debugger" => "启动调试器",
        "Edit tasks.json…" => "编辑 tasks.json…",
        "Edit debug.json…" => "编辑 debug.json…",
        "Continue" => "继续",
        "Step Over" => "单步跳过",
        "Step Into" => "单步进入",
        "Step Out" => "单步跳出",
        "Toggle Breakpoint" => "切换断点",
        "Edit Breakpoint" => "编辑断点",
        "Clear All Breakpoints" => "清除所有断点",
        "Window" => "窗口",
        "Minimize" => "最小化",
        "Zoom" => "缩放窗口",
        "Help" => "帮助",
        "View Release Notes Locally" => "查看本地发布说明",
        "View Telemetry" => "查看遥测数据",
        "View Dependency Licenses" => "查看依赖许可证",
        "Show Welcome" => "显示欢迎页",
        "File Bug Report..." => "报告问题…",
        "Request Feature..." => "建议功能…",
        "Email Us..." => "发送邮件…",
        "Documentation" => "文档",
        "Zed Repository" => "Zed 源码仓库",
        "Zed Twitter" => "Zed 的 Twitter",
        "Join the Team" => "加入团队",
        _ => return None,
    })
}
