use super::*;

#[derive(Clone, Copy, Debug)]
struct BedrockMainLayout {
    button_x: f32,
    button_w: f32,
    button_h: f32,
    gap: f32,
    top: f32,
    sign_in_x: f32,
    sign_in_y: f32,
    sign_in_w: f32,
    sign_in_h: f32,
    marketplace_y: f32,
    marketplace_h: f32,
    show_marketplace: bool,
    footer_y: f32,
    footer_h: f32,
    bell_x: f32,
    bell_w: f32,
    profile_x: f32,
    profile_w: f32,
    dressing_x: f32,
    dressing_w: f32,
}

/// Bedrock Pocket's main-menu proportions, expressed in GUI pixels so the layout
/// adapts to phone aspect ratio and Android GUI scale.
fn bedrock_main_layout(w: f32, h: f32) -> BedrockMainLayout {
    let (w, h) = (w.ceil(), h.ceil());
    let logo_w = (w * 0.55).clamp(240.0, 700.0).min((w - 24.0).max(1.0));
    let logo_y = h * 0.147;
    let logo_bottom = logo_y + logo_w * (44.0 / 256.0);
    let button_w = (w * 0.31).clamp(128.0, 300.0).min((w - 24.0).max(1.0));
    let button_h = (h * 0.105).clamp(24.0, 56.0);
    let gap = (h * 0.012).clamp(4.0, 8.0);
    let stack_h = button_h * 3.0 + gap * 2.0;
    let lower_bound = logo_bottom + 8.0;
    let top = (h * 0.40)
        .max(lower_bound)
        .min((h - stack_h - h * 0.12).max(lower_bound));
    let marketplace_y = top + stack_h + h * 0.012;
    let marketplace_h = (h * 0.105).clamp(28.0, 72.0);
    let show_marketplace = h >= 300.0;
    let sign_in_x = (w * 0.01).floor();
    let sign_in_y = (h * 0.67).floor();
    let sign_in_w = (w * 0.09).clamp(40.0, 94.0).min((w - 16.0).max(1.0));
    let sign_in_h = (h * 0.075).clamp(24.0, 48.0);
    let footer_y = (h * 0.80).floor();
    let footer_h = (h * 0.075).clamp(24.0, 48.0);
    let bell_x = (w * 0.01).floor();
    let bell_w = (w * 0.045).clamp(24.0, 48.0);
    let profile_x = (w * 0.075).floor();
    let profile_w = (w * 0.13).clamp(56.0, 160.0);
    let dressing_w = (w * 0.17).clamp(72.0, 220.0);
    BedrockMainLayout {
        button_x: ((w - button_w) * 0.5).floor(),
        button_w,
        button_h,
        gap,
        top,
        sign_in_x,
        sign_in_y,
        sign_in_w,
        sign_in_h,
        marketplace_y,
        marketplace_h,
        show_marketplace,
        footer_y,
        footer_h,
        bell_x,
        bell_w,
        profile_x,
        profile_w,
        dressing_x: (w * 0.745).min((w - dressing_w - 8.0).max(8.0)).max(8.0),
        dressing_w,
    }
}
impl Title {
    pub(super) fn buttons(&self, w: f32, h: f32) -> Vec<Button> {
        // The game rules draw and press their own.
        if self.rules.borrow().is_some() {
            return Vec::new();
        }
        let (w, h) = (w.ceil(), h.ceil());
        let b = |x: f32, y: f32, w: f32, label: &str, enabled: bool, id: u8| Button {
            x,
            y,
            w,
            height: 20.0,
            label: label.into(),
            enabled,
            id,
            icon: None,
            leading: None,
            trailing: None,
            action: None,
        };
        match &self.mode {
            Mode::Main => {
                if cfg!(target_os = "android") {
                    // Bedrock Pocket: Play, Settings and Realms; the Marketplace card
                    // keeps this project's Modpacks catalog reachable without changing its UI.
                    let layout = bedrock_main_layout(w, h);
                    let mut buttons = vec![
                        b(
                            layout.button_x,
                            layout.top,
                            layout.button_w,
                            &lang::get_or("menu.play", "Play"),
                            true,
                            1,
                        ),
                        b(
                            layout.button_x,
                            layout.top + layout.button_h + layout.gap,
                            layout.button_w,
                            &lang::get_or("menu.settings", "Settings"),
                            true,
                            3,
                        )
                        .does(crate::widgets::Action::Options),
                        b(
                            layout.button_x,
                            layout.top + (layout.button_h + layout.gap) * 2.0,
                            layout.button_w,
                            &lang::get_or("menu.realms", "Realms"),
                            true,
                            8,
                        ),
                    ];
                    for button in &mut buttons {
                        button.height = layout.button_h;
                    }

                    if layout.show_marketplace {
                        let mut marketplace = b(
                            layout.button_x - (w * 0.025).max(12.0),
                            layout.marketplace_y,
                            layout.button_w + (w * 0.025).max(12.0),
                            "Marketplace",
                            true,
                            9,
                        );
                        marketplace.height = layout.marketplace_h;
                        buttons.push(marketplace);
                    }

                    let mut sign_in = b(
                        layout.sign_in_x,
                        layout.sign_in_y,
                        layout.sign_in_w,
                        &lang::get_or("xbox.signin", "Sign In"),
                        true,
                        4,
                    );
                    sign_in.height = layout.sign_in_h;
                    buttons.push(sign_in);

                    let mut notifications = b(
                        layout.bell_x,
                        layout.footer_y,
                        layout.bell_w,
                        "",
                        true,
                        5,
                    );
                    notifications.height = layout.footer_h;
                    notifications.icon = Some(("bedrock/ui/icon_bell", 16.0));
                    buttons.push(notifications);

                    let mut profile = b(
                        layout.profile_x,
                        layout.footer_y,
                        layout.profile_w,
                        &lang::get_or("horizon.title.profile", "Profile"),
                        true,
                        80,
                    );
                    profile.height = layout.footer_h;
                    profile.leading = Some(("bedrock/ui/icon_steve", 16.0));
                    buttons.push(profile);

                    let mut dressing_room = b(
                        layout.dressing_x,
                        layout.footer_y,
                        layout.dressing_w,
                        &lang::get_or("horizon.title.dressing_room", "Dressing Room"),
                        true,
                        81,
                    );
                    dressing_room.height = layout.footer_h;
                    buttons.push(dressing_room);
                    buttons
                } else {
                    // Keep the original desktop menu untouched.
                    let cx = (w / 2.0).floor();
                    let y = (h / 4.0).floor() + 48.0;
                    let mut buttons = vec![
                        b(
                            cx - 100.0,
                            y,
                            200.0,
                            &lang::get_or("menu.singleplayer", "Singleplayer"),
                            true,
                            1,
                        ),
                        b(
                            cx - 100.0,
                            y + 24.0,
                            200.0,
                            &lang::get_or("menu.multiplayer", "Multiplayer"),
                            self.allows_multiplayer,
                            4,
                        ),
                        b(
                            cx - 100.0,
                            y + 48.0,
                            200.0,
                            &lang::get_or("menu.online", "Minecraft Realms"),
                            self.allows_multiplayer,
                            8,
                        ),
                        b(
                            cx - 100.0,
                            y + 96.0,
                            98.0,
                            &lang::get_or("menu.options", "Options..."),
                            true,
                            3,
                        )
                        .does(crate::widgets::Action::Options),
                        b(
                            cx + 2.0,
                            y + 96.0,
                            98.0,
                            &lang::get_or("menu.quit", "Quit Game"),
                            true,
                            2,
                        )
                        .does(crate::widgets::Action::Exit),
                    ];
                    for (i, (key, plain, id, icon)) in [
                        ("gui.friends.open", "Friends", 5, "friends/friends"),
                        ("options.language", "Language...", 6, "icon/language"),
                        (
                            "options.accessibility",
                            "Accessibility Settings...",
                            7,
                            "icon/accessibility",
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let mut button = b(
                            cx - 34.0 + i as f32 * 24.0,
                            y + 72.0,
                            20.0,
                            &lang::get_or(key, plain),
                            id != 5 || crate::net::joins_friends(),
                            id,
                        );
                        button.icon = Some((icon, 15.0));
                        buttons.push(button);
                    }
                    if crate::accounts::in_game() {
                        buttons.push(b(4.0, 4.0, 120.0, &account::main_label(), true, 80));
                    }
                    buttons
                }
            }
            Mode::Select { worlds, selected } => {
                let world = selected.and_then(|i| worlds.get(i));
                // SelectWorldScreen.updateButtonStatus: primaryActionMessage, canEdit, canRecreate.
                let corrupted = world.is_some_and(|w| w.corrupted);
                let editable = world.is_some_and(WorldEntry::can_edit);
                let play = if corrupted {
                    lang::get_or("recover_world.button", "Attempt to Recover")
                } else if world.is_some_and(|w| w.file_fixing) {
                    lang::get_or("selectWorld.upgrade_and_play", "Upgrade and Play")
                } else {
                    lang::get_or("selectWorld.select", "Play Selected World")
                };
                vec![
                    b(
                        (w / 2.0).floor() - 154.0,
                        h - 52.0,
                        150.0,
                        &play,
                        world.is_some_and(WorldEntry::can_play),
                        10,
                    ),
                    b(
                        (w / 2.0).floor() + 4.0,
                        h - 52.0,
                        150.0,
                        &lang::get_or("selectWorld.create", "Create New World"),
                        true,
                        11,
                    ),
                    b(
                        (w / 2.0).floor() - 154.0,
                        h - 28.0,
                        71.0,
                        &lang::get_or("selectWorld.edit", "Edit"),
                        editable,
                        13,
                    ),
                    b(
                        (w / 2.0).floor() - 75.0,
                        h - 28.0,
                        71.0,
                        &lang::get_or("selectWorld.delete", "Delete"),
                        selected.is_some(),
                        14,
                    ),
                    b(
                        (w / 2.0).floor() + 4.0,
                        h - 28.0,
                        71.0,
                        &lang::get_or("selectWorld.recreate", "Re-Create"),
                        editable,
                        15,
                    ),
                    b(
                        (w / 2.0).floor() + 83.0,
                        h - 28.0,
                        71.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        12,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Create {
                creative, options, ..
            } => create_world::buttons(w, h, *creative, options, self.preset_data.is_some()),
            Mode::CreateFlat { flat, .. } => flat::buttons(w, h, flat),
            Mode::CreateBuffet { buffet, .. } => buffet::buttons(w, h, buffet),
            Mode::CreatePreset { .. } => vec![
                b(
                    w / 2.0 - 155.0,
                    h - 28.0,
                    150.0,
                    &lang::get("gui.done"),
                    true,
                    94,
                )
                .does(crate::widgets::Action::Done),
                b(
                    w / 2.0 + 5.0,
                    h - 28.0,
                    150.0,
                    &lang::get("gui.cancel"),
                    true,
                    95,
                )
                .does(crate::widgets::Action::Back),
            ],
            Mode::Edit {
                world,
                name,
                adopt_regions,
                ..
            } => {
                let x = (w / 2.0).floor() - 100.0;
                let top = edit_top(h);
                let mut buttons = vec![
                    b(
                        x,
                        top + 64.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.resetIcon", "Reset Icon"),
                        self.saves.join(&world.folder).join("icon.png").is_file(),
                        30,
                    ),
                    b(
                        x,
                        top + 89.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.openFolder", "Open World Folder"),
                        true,
                        31,
                    ),
                    b(
                        x,
                        top + 114.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.backup", "Make Backup"),
                        true,
                        32,
                    ),
                    b(
                        x,
                        top + 139.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.backupFolder", "Open Backups Folder"),
                        true,
                        33,
                    ),
                    b(
                        x,
                        top + 164.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.optimize", "Optimize World"),
                        true,
                        34,
                    ),
                    b(
                        x,
                        top + 214.0,
                        98.0,
                        &lang::get_or("selectWorld.edit.save", "Save"),
                        !name.trim().is_empty(),
                        35,
                    ),
                    b(
                        x + 102.0,
                        top + 214.0,
                        98.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        36,
                    )
                    .does(crate::widgets::Action::Cancel),
                ];
                // Horizon's opt-in (#2554), in the row vanilla leaves empty above Save.
                if *adopt_regions {
                    buttons.push(b(
                        x,
                        top + 189.0,
                        200.0,
                        &lang::get("horizon.biome_regions.adopt.button"),
                        true,
                        98,
                    ));
                }
                buttons
            }
            Mode::AdoptBiomeRegions { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get("horizon.biome_regions.adopt.confirm"),
                        true,
                        99,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        100,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Delete { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get_or("selectWorld.deleteButton", "Delete"),
                        true,
                        37,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        38,
                    )
                    .does(crate::widgets::Action::Cancel),
                ]
            }
            Mode::LowDiskSpace { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get_or("gui.continue", "Continue"),
                        true,
                        94,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        95,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::MissingMods { .. } => {
                let (_, _, narrow) = missing_mods::layout(w, h);
                let button_width = if narrow { (w - 20.0).min(300.0) } else { 150.0 };
                let center = (w - button_width) / 2.0;
                let y = h - if narrow { 76.0 } else { 52.0 };
                vec![
                    // Don't Open is the default: first, and what Escape does.
                    b(
                        center,
                        y + if narrow { 48.0 } else { 24.0 },
                        button_width,
                        &lang::get("horizon.missing_mods.dont_open"),
                        true,
                        101,
                    )
                    .does(crate::widgets::Action::Cancel),
                    b(
                        if narrow {
                            center
                        } else {
                            (w / 2.0).floor() - 152.0
                        },
                        y,
                        button_width,
                        &lang::get("horizon.missing_mods.backup_open"),
                        true,
                        102,
                    ),
                    b(
                        if narrow {
                            center
                        } else {
                            (w / 2.0).floor() + 2.0
                        },
                        y + if narrow { 24.0 } else { 0.0 },
                        button_width,
                        &lang::get("horizon.missing_mods.open"),
                        true,
                        103,
                    ),
                ]
            }
            Mode::MissingBiomeRegions { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get("horizon.biome_regions.missing.open_vanilla"),
                        true,
                        96,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get("horizon.biome_regions.missing.dont_open"),
                        true,
                        97,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Recover { issues, .. } => {
                let y = recover_buttons_top(h, self.message_lines.get());
                // The restore button is active only when level.dat is the broken one
                // and level.dat_old reads.
                vec![
                    b(
                        (w / 2.0).floor() - 60.0,
                        y,
                        120.0,
                        &lang::get_or("recover_world.restore", "Attempt to Restore"),
                        issues[0].is_some() && issues[1].is_none(),
                        90,
                    ),
                    b(
                        (w / 2.0).floor() - 60.0,
                        y + 28.0,
                        120.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        91,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Recovered { success: true, .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get_or("gui.continue", "Continue"),
                        true,
                        92,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        93,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Recovered { success: false, .. } => {
                // AlertScreen.init: the button follows the text, kept inside the screen.
                let y = (90.0 + self.message_lines.get() as f32 * 9.0 + 12.0)
                    .max(h / 6.0 + 96.0)
                    .min(h - 24.0);
                vec![
                    b(
                        (w / 2.0).floor() - 75.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        93,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Error { alert, .. } => {
                let lines = self.message_lines.get();
                let y = if alert.is_some() {
                    // AlertScreen.init: the button follows the text, kept inside the screen.
                    (90.0 + lines as f32 * 9.0 + 12.0)
                        .max(h / 6.0 + 96.0)
                        .min(h - 24.0)
                } else {
                    confirm_top(h, lines) + 41.0 + lines as f32 * 9.0
                };
                vec![
                    b(
                        (w / 2.0).floor() - 75.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        39,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::BackupBeforeUpgrade { .. } => {
                // BackupConfirmScreen.init: the buttons sit under the text at fixed offsets.
                let y = 109.0 + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 155.0,
                        y,
                        150.0,
                        &lang::get_or(
                            "selectWorld.backupJoinConfirmButton",
                            "Create Backup and Load",
                        ),
                        true,
                        40,
                    ),
                    b(
                        (w / 2.0).floor() + 5.0,
                        y,
                        150.0,
                        &lang::get_or("selectWorld.backupJoinSkipButton", "I Know What I'm Doing!"),
                        true,
                        41,
                    ),
                    b(
                        (w / 2.0).floor() - 75.0,
                        y + 24.0,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        42,
                    )
                    .does(crate::widgets::Action::Cancel),
                ]
            }
            Mode::OptimizeConfirm { .. } => {
                // BackupConfirmScreen.init with the Erase Cached Data box: the buttons sit
                // under the text at fixed offsets.
                let y = 100.0 + (self.message_lines.get() as f32 + 1.0) * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 155.0,
                        y,
                        150.0,
                        &lang::get_or(
                            "optimizeWorld.confirm.proceed",
                            "Create Backup and Optimize",
                        ),
                        true,
                        43,
                    ),
                    b(
                        (w / 2.0).floor() + 5.0,
                        y,
                        150.0,
                        &lang::get_or("selectWorld.backupJoinSkipButton", "I Know What I'm Doing!"),
                        true,
                        44,
                    ),
                    b(
                        (w / 2.0).floor() - 75.0,
                        y + 24.0,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        45,
                    )
                    .does(crate::widgets::Action::Cancel),
                ]
            }
            // No `does`: Escape is inert here on purpose, so B is too. A on the button stops it.
            Mode::Optimize { .. } => vec![b(
                (w / 2.0).floor() - 100.0,
                (h / 4.0).floor() + 150.0,
                200.0,
                &lang::get_or("gui.cancel", "Cancel"),
                true,
                46,
            )],
            Mode::MultiplayerWarning { .. } => {
                let lines = self.message_lines.get();
                let y = warning_top(h, lines) + 82.0 + lines as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 154.0,
                        y,
                        150.0,
                        &lang::get_or("gui.proceed", "Proceed"),
                        true,
                        70,
                    ),
                    b(
                        (w / 2.0).floor() + 4.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        71,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Onboarding(_) => self.onboarding_buttons(w, h),
            Mode::BanNotice(_) => {
                // ConfirmLinkScreen.addButtons: Open in Browser, Copy to Clipboard, then the
                // notice's Acknowledge, 100 wide each.
                let labels = [
                    lang::get_or("chat.link.open", "Open in Browser"),
                    lang::get_or("chat.copy", "Copy to Clipboard"),
                    lang::get_or("gui.acknowledge", "Acknowledge"),
                ];
                let positions = self.ban_buttons.get();
                (0..3)
                    .map(|i| {
                        b(
                            positions[i].0,
                            positions[i].1,
                            100.0,
                            &labels[i],
                            true,
                            120 + i as u8,
                        )
                    })
                    .collect()
            }
            Mode::Backup { .. } => Vec::new(),
            Mode::Account(screen) => screen
                .buttons(w, h)
                .into_iter()
                .map(|(x, y, bw, label, enabled, id)| b(x, y, bw, &label, enabled, id))
                .collect(),
            Mode::Multiplayer(screen) => screen
                .buttons(w, h)
                .into_iter()
                .map(|(x, y, bw, label, enabled, id)| {
                    let mut button = b(x, y, bw, &label, enabled, id);
                    button.action = crate::multiplayer::button_action(id);
                    button
                })
                .collect(),
            Mode::Realms(screen) => screen
                .buttons(w, h)
                .into_iter()
                .map(|(x, y, bw, label, enabled, id, icon)| {
                    let mut btn = b(x, y, bw, &label, enabled, id);
                    btn.icon = icon;
                    btn
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod bedrock_layout_tests {
    use super::*;

    #[test]
    fn bedrock_main_menu_keeps_the_primary_stack_and_footer_in_their_own_regions() {
        for (w, h) in [(960.0, 523.0), (480.0, 320.0), (427.0, 240.0)] {
            let layout = bedrock_main_layout(w, h);
            let stack_bottom = layout.top + layout.button_h * 3.0 + layout.gap * 2.0;
            assert!((layout.button_x + layout.button_w / 2.0 - w / 2.0).abs() < 0.01);
            assert!((layout.button_w / w - 0.31).abs() < 0.015);
            assert!(layout.top >= h * 0.34);
            assert!(stack_bottom < layout.marketplace_y);
            assert_eq!(layout.show_marketplace, h >= 300.0);
            if layout.show_marketplace {
                assert!(layout.marketplace_y > layout.top);
                assert!(layout.marketplace_y + layout.marketplace_h <= h * 0.90);
            }
            assert!(layout.sign_in_x < layout.button_x);
            assert!(layout.sign_in_y > layout.top);
            assert!((layout.footer_y / h - 0.67).abs() < 0.01);
            assert!(layout.bell_x < layout.profile_x);
            assert!(layout.profile_x + layout.profile_w < layout.dressing_x);
            assert!(layout.dressing_x + layout.dressing_w <= w - 8.0);
        }
    }
}
