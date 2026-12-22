//! StatusNotifierItem tray icons, menu and tooltips.

use std::sync::mpsc::Sender;

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{StandardItem, SubMenu};
use ksni::{MenuItem, ToolTip};

use crate::control::Command;
use crate::i18n::I18n;
use crate::metrics::{Snapshot, format_size};
use crate::tray_icons::{MetricKind, gauge_icons};

pub type TrayHandle = Handle<Tray>;

/// GNOME Shell inserts every new AppIndicator at the same panel index, so the
/// item spawned last ends up leftmost. Spawn in reverse of the desired
/// left-to-right order (CPU, memory, disk) to get that order in the top bar.
const SPAWN_ORDER: [MetricKind; 3] = [MetricKind::Disk, MetricKind::Memory, MetricKind::Cpu];

pub struct Tray {
    kind: MetricKind,
    snapshot: Snapshot,
    i18n: I18n,
    tx: Sender<Command>,
}

impl Tray {
    fn percent(&self) -> u8 {
        match self.kind {
            MetricKind::Cpu => self.snapshot.cpu.percent,
            MetricKind::Memory => self.snapshot.memory.percent,
            MetricKind::Disk => self.snapshot.root.percent,
        }
    }

    fn percent_arg(&self) -> String {
        self.percent().to_string()
    }

    fn title_text(&self) -> String {
        match self.kind {
            MetricKind::Cpu => self.i18n.tf(
                "menu_cpu",
                &[("percent", self.snapshot.cpu.percent.to_string())],
            ),
            MetricKind::Memory => self.i18n.tf(
                "menu_memory",
                &[
                    ("percent", self.snapshot.memory.percent.to_string()),
                    ("used", format_size(self.snapshot.memory.used)),
                    ("total", format_size(self.snapshot.memory.total)),
                ],
            ),
            MetricKind::Disk => self.i18n.tf(
                "menu_disk",
                &[
                    ("mount", "/".to_string()),
                    ("percent", self.snapshot.root.percent.to_string()),
                    ("used", format_size(self.snapshot.root.used)),
                    ("total", format_size(self.snapshot.root.total)),
                ],
            ),
        }
    }

    fn tooltip_text(&self) -> String {
        match self.kind {
            MetricKind::Cpu => self
                .i18n
                .tf("tooltip_cpu", &[("percent", self.percent_arg())]),
            MetricKind::Memory => self.i18n.tf(
                "tooltip_memory",
                &[
                    ("percent", self.snapshot.memory.percent.to_string()),
                    ("used", format_size(self.snapshot.memory.used)),
                    ("total", format_size(self.snapshot.memory.total)),
                ],
            ),
            MetricKind::Disk => self.i18n.tf(
                "tooltip_disk",
                &[
                    ("mount", "/".to_string()),
                    ("percent", self.snapshot.root.percent.to_string()),
                    ("used", format_size(self.snapshot.root.used)),
                    ("total", format_size(self.snapshot.root.total)),
                ],
            ),
        }
    }

    fn accessible_text(&self) -> String {
        match self.kind {
            MetricKind::Cpu => self
                .i18n
                .tf("accessible_cpu", &[("percent", self.percent_arg())]),
            MetricKind::Memory => self
                .i18n
                .tf("accessible_memory", &[("percent", self.percent_arg())]),
            MetricKind::Disk => self.i18n.tf(
                "accessible_disk",
                &[("mount", "/".to_string()), ("percent", self.percent_arg())],
            ),
        }
    }

    fn menu_items(&self) -> Vec<MenuItem<Self>> {
        let mut items = Vec::new();
        items.push(disabled_item(self.i18n.tf(
            "menu_cpu",
            &[("percent", self.snapshot.cpu.percent.to_string())],
        )));
        items.push(disabled_item(self.i18n.tf(
            "menu_memory",
            &[
                ("percent", self.snapshot.memory.percent.to_string()),
                ("used", format_size(self.snapshot.memory.used)),
                ("total", format_size(self.snapshot.memory.total)),
            ],
        )));
        items.push(disabled_item(self.i18n.tf(
            "menu_disk",
            &[
                ("mount", "/".to_string()),
                ("percent", self.snapshot.root.percent.to_string()),
                ("used", format_size(self.snapshot.root.used)),
                ("total", format_size(self.snapshot.root.total)),
            ],
        )));

        if !self.snapshot.others.is_empty() {
            let submenu = self
                .snapshot
                .others
                .iter()
                .map(|disk| {
                    disabled_item(self.i18n.tf(
                        "menu_disk_entry",
                        &[
                            ("mount", disk.mount.clone()),
                            ("percent", disk.reading.percent.to_string()),
                            ("used", format_size(disk.reading.used)),
                            ("total", format_size(disk.reading.total)),
                        ],
                    ))
                })
                .collect();
            items.push(
                SubMenu {
                    label: self.i18n.t("other_disks"),
                    enabled: true,
                    submenu,
                    ..Default::default()
                }
                .into(),
            );
        }

        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: self.i18n.t("quit"),
                icon_name: "application-exit-symbolic".to_string(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send(Command::Quit);
                }),
                ..Default::default()
            }
            .into(),
        );
        items
    }
}

fn disabled_item(label: String) -> MenuItem<Tray> {
    StandardItem {
        label,
        enabled: false,
        ..Default::default()
    }
    .into()
}

impl ksni::Tray for Tray {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        self.kind.id().to_string()
    }

    fn category(&self) -> ksni::Category {
        ksni::Category::SystemServices
    }

    fn title(&self) -> String {
        self.title_text()
    }

    fn status(&self) -> ksni::Status {
        ksni::Status::Active
    }

    fn icon_name(&self) -> String {
        // GNOME's appindicator host prefers a non-empty icon name over a
        // pixmap, so items drawn as pixmaps leave the name empty.
        String::new()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        gauge_icons(self.kind, self.percent())
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            icon_pixmap: gauge_icons(self.kind, self.percent()),
            title: self.title_text(),
            description: self.tooltip_text(),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        self.menu_items()
    }

    fn x_ayatana_label(&self) -> String {
        format!("{}%", self.percent())
    }

    fn x_ayatana_label_guide(&self) -> String {
        "100%".to_string()
    }

    fn x_ayatana_ordering_index(&self) -> u32 {
        self.kind.ordering_index()
    }

    fn icon_accessible_desc(&self) -> String {
        self.accessible_text()
    }
}

pub fn spawn(
    snapshot: Snapshot,
    i18n: I18n,
    tx: Sender<Command>,
) -> Result<Vec<TrayHandle>, ksni::Error> {
    let mut handles = Vec::new();
    for kind in SPAWN_ORDER {
        let tray = Tray {
            kind,
            snapshot: snapshot.clone(),
            i18n: i18n.clone(),
            tx: tx.clone(),
        };
        match tray.assume_sni_available(true).spawn() {
            Ok(handle) => handles.push(handle),
            Err(error) => {
                for handle in &handles {
                    handle.shutdown().wait();
                }
                return Err(error);
            }
        }
    }
    Ok(handles)
}

pub fn update(handles: &[TrayHandle], snapshot: Snapshot) {
    for handle in handles {
        let snapshot = snapshot.clone();
        handle.update(move |tray| tray.snapshot = snapshot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;
    use crate::metrics::{DiskInfo, Reading};
    use ksni::Tray as _;
    use std::sync::mpsc;

    fn sample_snapshot() -> Snapshot {
        Snapshot {
            cpu: Reading {
                percent: 37,
                used: 0,
                total: 0,
            },
            memory: Reading {
                percent: 58,
                used: 9_000_000_000,
                total: 16_000_000_000,
            },
            root: Reading {
                percent: 81,
                used: 400_000_000_000,
                total: 500_000_000_000,
            },
            others: vec![DiskInfo {
                mount: "/home".to_string(),
                reading: Reading {
                    percent: 45,
                    used: 90_000_000_000,
                    total: 200_000_000_000,
                },
            }],
        }
    }

    #[test]
    fn labels_titles_and_menus_are_localized() {
        let (tx, _rx) = mpsc::channel();
        let i18n = I18n::load_for(Lang::Ru);
        let tray = Tray {
            kind: MetricKind::Cpu,
            snapshot: sample_snapshot(),
            i18n,
            tx,
        };
        assert_eq!(tray.id(), "statusbar-cpu");
        assert_eq!(tray.x_ayatana_label(), "37%");
        assert_eq!(tray.x_ayatana_label_guide(), "100%");
        assert_eq!(tray.title(), "ЦП: 37%");
        assert_eq!(tray.icon_accessible_desc(), "Загрузка ЦП 37%");
        let labels: Vec<String> = tray
            .menu()
            .into_iter()
            .filter_map(|item| match item {
                MenuItem::Standard(item) => Some(item.label),
                MenuItem::SubMenu(item) => Some(item.label),
                _ => None,
            })
            .collect();
        assert_eq!(labels[0], "ЦП: 37%");
        assert!(labels[1].starts_with("Память: 58%"));
        assert!(labels[2].starts_with("Диск /: 81%"));
        assert_eq!(labels[3], "Другие диски");
        assert_eq!(labels[4], "Выход");
    }

    #[test]
    fn other_disks_submenu_lists_local_partitions() {
        let (tx, _rx) = mpsc::channel();
        let tray = Tray {
            kind: MetricKind::Disk,
            snapshot: sample_snapshot(),
            i18n: I18n::load_for(Lang::En),
            tx,
        };
        let menu = tray.menu();
        let submenu = menu.iter().find_map(|item| match item {
            MenuItem::SubMenu(submenu) => Some(submenu),
            _ => None,
        });
        let submenu = submenu.expect("other disks submenu");
        assert_eq!(submenu.label, "Other disks");
        assert_eq!(submenu.submenu.len(), 1);
        match &submenu.submenu[0] {
            MenuItem::Standard(item) => assert!(item.label.starts_with("/home — 45%")),
            other => panic!("unexpected submenu item: {other:?}"),
        }
    }

    #[test]
    fn tray_items_use_cpu_memory_disk_order() {
        assert_eq!(
            SPAWN_ORDER,
            [MetricKind::Disk, MetricKind::Memory, MetricKind::Cpu]
        );
        assert_eq!(MetricKind::Cpu.ordering_index(), 10);
        assert_eq!(MetricKind::Memory.ordering_index(), 20);
        assert_eq!(MetricKind::Disk.ordering_index(), 30);
    }

    #[test]
    fn quit_item_sends_the_command() {
        let (tx, rx) = mpsc::channel();
        let tray = Tray {
            kind: MetricKind::Memory,
            snapshot: sample_snapshot(),
            i18n: I18n::load_for(Lang::En),
            tx,
        };
        let mut menu = tray.menu();
        let quit = menu.pop().expect("quit item");
        match quit {
            MenuItem::Standard(item) => {
                assert_eq!(item.label, "Quit");
                let mut tray = tray;
                (item.activate)(&mut tray);
            }
            other => panic!("unexpected quit item: {other:?}"),
        }
        assert_eq!(rx.try_recv().unwrap(), Command::Quit);
    }
}
