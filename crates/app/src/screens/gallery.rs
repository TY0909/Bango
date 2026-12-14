//! The design system gallery: every ui component, in its variants, sizes
//! and states, in the current appearance.
//!
//! The design guide asks every app to keep one page like this: new
//! components are reviewed here, in light and dark, before features use
//! them.

use nsh_core::prelude::*;

use bango_core::{Bangumi, BangumiId, BangumiKind, SubgroupId, SubtitleGroup, Weekday};

use crate::{shell::AppState, ui};

/// Local interactive demo state owned solely by the development gallery.
#[derive(Clone, Copy)]
struct GalleryDemo {
    presses: Signal<u32>,
    text: Signal<String>,
    switch_on: Signal<bool>,
    checkbox_on: Signal<bool>,
    tab: Signal<SharedString>,
    menu_choice: Signal<SharedString>,
    select_value: Signal<SharedString>,
}

impl GalleryDemo {
    fn new() -> Self {
        Self {
            presses: signal(0_u32),
            text: signal(String::new()),
            switch_on: signal(false),
            checkbox_on: signal(true),
            tab: signal(SharedString::from("all")),
            menu_choice: signal(SharedString::default()),
            select_value: signal(SharedString::from("tv")),
        }
    }
}

/// The gallery page.
pub fn page(state: AppState) -> impl IntoElement {
    let demo = GalleryDemo::new();
    let nav = state.nav();
    view()
        .size_full()
        .flex_col()
        .child(super::secondary_header(state, move || nav.close_gallery()))
        .child(
            scroll().flex_1().w_full().child(
                view().w_full().items_center().p_6().child(
                    ui::page_container()
                        .gap_8()
                        .child(intro(demo))
                        .child(typography())
                        .child(buttons(demo))
                        .child(inputs(demo))
                        .child(selection(demo))
                        .child(posters(demo))
                        .child(badges())
                        .child(rows())
                        .child(overlays(demo))
                        .child(windows(state))
                        .child(loading())
                        .child(toasts_section(state))
                        .child(feedback())
                        .child(domain()),
                ),
            ),
        )
}

/// What the gallery is for and what the demo interactions counted.
fn intro(demo: GalleryDemo) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .child(
            ui::text(
                "每个控件在浅色与深色下的变体、尺寸和状态。新增控件先在这里评审,再给功能使用。",
            )
            .tone(ui::TextTone::Muted),
        )
        .child(ui::text(move || format!("交互 {}", demo.presses.get())).tone(ui::TextTone::Muted))
}

/// A titled section of the gallery.
fn section(title: &'static str, body: impl IntoElement) -> impl IntoElement {
    view()
        .flex_col()
        .gap_3()
        .child(
            ui::text(title)
                .size(ui::TextSize::Base)
                .weight(ui::TextWeight::Semibold),
        )
        .child(body)
}

/// Typography tones, sizes, and weights.
fn typography() -> impl IntoElement {
    section(
        "文字与语义色",
        ui::card()
            .gap(8.0)
            .child(
                ui::text("页面主标题 (Xl · Semibold)")
                    .size(ui::TextSize::Xl)
                    .weight(ui::TextWeight::Semibold),
            )
            .child(ui::text("正文默认样式 (Sm · Default)"))
            .child(
                ui::text("次要说明文字 (Xs · Muted)")
                    .size(ui::TextSize::Xs)
                    .tone(ui::TextTone::Muted),
            )
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_4()
                    .child(ui::text("强调 (Primary)").tone(ui::TextTone::Primary))
                    .child(ui::text("成功 (Success)").tone(ui::TextTone::Success))
                    .child(ui::text("警示 (Danger)").tone(ui::TextTone::Danger)),
            ),
    )
}

/// Poster frames, placeholders, badges, and interactive poster cards.
fn posters(demo: GalleryDemo) -> impl IntoElement {
    section(
        "海报与交互卡片",
        ui::card().gap(16.0).child(
            view()
                .flex_row()
                .flex_wrap()
                .items_start()
                .gap_4()
                .child(
                    view().w_44().child(
                        ui::interactive_card("示例海报卡片")
                            .on_press(move || demo.presses.update(|n| *n += 1))
                            .child(
                                ui::poster(ui::PosterSize::Card)
                                    .badge(|| Some(("已订阅".to_owned(), ui::BadgeTone::Neutral))),
                            )
                            .child(ui::card_title("无封面占位海报卡片")),
                    ),
                )
                .child(ui::poster(ui::PosterSize::Detail))
                .child(
                    view()
                        .w_44()
                        .child(ui::poster(ui::PosterSize::Card).skeleton(true)),
                ),
        ),
    )
}

/// Buttons: variants, sizes, icons and states.
fn buttons(demo: GalleryDemo) -> impl IntoElement {
    let variants = view()
        .flex_row()
        .flex_wrap()
        .gap_2()
        .items_center()
        .child(ui::button("主按钮").on_press(move || demo.presses.update(|n| *n += 1)))
        .child(ui::button("次按钮").variant(ui::ButtonVariant::Secondary))
        .child(ui::button("描边").variant(ui::ButtonVariant::Outline))
        .child(ui::button("幽灵").variant(ui::ButtonVariant::Ghost))
        .child(ui::button("删除").variant(ui::ButtonVariant::Danger));

    let sizes = view()
        .flex_row()
        .flex_wrap()
        .gap_2()
        .items_center()
        .child(ui::button("小号").size(ui::ButtonSize::Sm))
        .child(ui::button("常规"))
        .child(ui::button("禁用").disabled(true))
        .child(ui::button("选中").selected(true))
        .child(ui::button("下载").leading_icon(ui::IconName::Download));

    let icon_buttons = view()
        .flex_row()
        .flex_wrap()
        .gap_2()
        .items_center()
        .child(ui::icon_button(ui::IconName::Search, "搜索"))
        .child(ui::icon_button(ui::IconName::Download, "下载").variant(ui::ButtonVariant::Outline))
        .child(ui::icon_button(ui::IconName::Settings, "设置").variant(ui::ButtonVariant::Primary))
        .child(ui::icon_button(ui::IconName::Close, "关闭").disabled(true));

    section(
        "按钮",
        ui::card()
            .gap(12.0)
            .child(variants)
            .child(sizes)
            .child(ui::separator())
            .child(icon_buttons),
    )
}

/// Inputs: the text field and its field wrapper.
fn inputs(demo: GalleryDemo) -> impl IntoElement {
    let text_control = view().w_full().child(
        ui::input(move || demo.text.get(), "输入番剧名称")
            .on_change(move |value| demo.text.set(value.to_owned())),
    );
    section(
        "输入",
        ui::card()
            .gap(16.0)
            .child(
                ui::field("搜索")
                    .description("按标题或字幕组筛选")
                    .control(text_control),
            )
            .child(
                ui::field("错误状态")
                    .error("这个名字没有匹配的番剧")
                    .control(
                        ui::input(move || demo.text.get(), "错误示例")
                            .on_change(move |value| demo.text.set(value.to_owned())),
                    ),
            )
            .child(
                // Bound, not read once: a value read in the component body
                // would describe the first render forever.
                ui::text(move || text_or_empty(demo))
                    .size(ui::TextSize::Xs)
                    .tone(ui::TextTone::Muted),
            ),
    )
}

/// What the demo field currently holds, for the gallery to show.
fn text_or_empty(demo: GalleryDemo) -> String {
    let text = demo.text.get();
    if text.is_empty() {
        "当前输入:(空)".to_owned()
    } else {
        format!("当前输入:{text}")
    }
}

/// Switches, checkboxes and tabs.
fn selection(demo: GalleryDemo) -> impl IntoElement {
    section(
        "选择",
        ui::card()
            .gap(16.0)
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(ui::switch(
                        move || demo.switch_on.get(),
                        "自动下载新一集",
                        move |on| demo.switch_on.set(on),
                    ))
                    .child(ui::text("自动下载新一集")),
            )
            .child(ui::separator())
            .child(ui::checkbox(
                move || demo.checkbox_on.get(),
                "下载完成后提醒",
                move |checked| demo.checkbox_on.set(checked),
            ))
            .child(ui::separator())
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(view().w_48().child(ui::select(
                        vec![
                            ui::select_option("all", "全部类型"),
                            ui::select_option("tv", "TV"),
                            ui::select_option("movie", "剧场版"),
                        ],
                        move || demo.select_value.get(),
                        "选择类型",
                        move |value| demo.select_value.set(SharedString::from(value.to_owned())),
                    )))
                    .child(
                        ui::text(move || format!("当前选择:{}", demo.select_value.get()))
                            .size(ui::TextSize::Xs)
                            .tone(ui::TextTone::Muted),
                    ),
            )
            .child(ui::separator())
            .child(ui::tabs(
                vec![
                    ui::tab("all", "全部"),
                    ui::tab("tv", "TV"),
                    ui::tab("movie", "剧场版"),
                ],
                move || demo.tab.get(),
                move |id| demo.tab.set(SharedString::from(id.to_owned())),
            ))
            .child(
                ui::text(move || format!("当前分类:{}", demo.tab.get()))
                    .size(ui::TextSize::Xs)
                    .tone(ui::TextTone::Muted),
            ),
    )
}

/// Overlays: tooltip, popover and menu.
fn overlays(demo: GalleryDemo) -> impl IntoElement {
    let tooltip_row = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(ui::icon_button(ui::IconName::Search, "搜索").tooltip("在搜索页查找番剧"))
        .child(ui::icon_button(ui::IconName::Download, "下载中心").tooltip("打开下载中心"))
        .child(
            ui::text("指针停在图标上,或用 Tab 移来焦点")
                .size(ui::TextSize::Xs)
                .tone(ui::TextTone::Muted),
        );
    let popover_row = ui::popover(
        ui::button("筛选").variant(ui::ButtonVariant::Outline),
        view()
            .flex_col()
            .gap_2()
            .child(ui::text("按季度筛选"))
            .child(
                ui::text("浮层由 nsh_base 定位、翻转,Escape 关闭。")
                    .size(ui::TextSize::Xs)
                    .tone(ui::TextTone::Muted),
            ),
    );
    let menu_row = view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            ui::menu(ui::button("操作").variant(ui::ButtonVariant::Outline))
                .item("复制磁力链接", move || {
                    demo.menu_choice.set(SharedString::from("复制磁力链接"))
                })
                .item("在浏览器中打开", move || {
                    demo.menu_choice.set(SharedString::from("在浏览器中打开"))
                })
                .separator()
                .disabled_item("重新下载(已在进行)")
                .destructive_item("移出订阅", move || {
                    demo.menu_choice.set(SharedString::from("移出订阅"))
                }),
        )
        .child(
            ui::text(move || {
                let choice = demo.menu_choice.get();
                if choice.is_empty() {
                    "当前选择:(无)".to_owned()
                } else {
                    format!("当前选择:{choice}")
                }
            })
            .size(ui::TextSize::Xs)
            .tone(ui::TextTone::Muted),
        );
    section(
        "浮层",
        ui::card()
            .gap(16.0)
            .child(tooltip_row)
            .child(ui::separator())
            .child(popover_row)
            .child(ui::separator())
            .child(menu_row),
    )
}

/// Dialog and sheet: the two window-level surfaces.
fn windows(state: AppState) -> impl IntoElement {
    let chrome = state.chrome();
    section(
        "窗口级浮层",
        ui::card().child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(
                    ui::button("打开对话框")
                        .variant(ui::ButtonVariant::Secondary)
                        .on_press(move || chrome.set_about_open(true)),
                )
                .child(
                    ui::button("打开抽屉")
                        .variant(ui::ButtonVariant::Outline)
                        .on_press(move || chrome.set_sheet_open(true)),
                ),
        ),
    )
}

/// Loading: skeletons and the progress state.
fn loading() -> impl IntoElement {
    section("加载", ui::card().gap(16.0).child(ui::skeleton_lines(3)))
}

/// Toasts: a short confirmation at the window's corner.
fn toasts_section(state: AppState) -> impl IntoElement {
    section(
        "提示",
        ui::card().child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    ui::button("显示提示")
                        .variant(ui::ButtonVariant::Secondary)
                        .on_press(move || state.toasts().show("已复制磁力链接")),
                )
                .child(
                    ui::text("3 秒后自动消失,指针悬停可暂停。")
                        .size(ui::TextSize::Xs)
                        .tone(ui::TextTone::Muted),
                ),
        ),
    )
}

/// Avatars and list rows.
fn rows() -> impl IntoElement {
    section(
        "列表行",
        ui::card()
            .gap(0.0)
            .child(
                ui::list_item("葬送的芙莉莲")
                    .subtitle("樱都字幕组 · 更新至第 28 话")
                    .leading(ui::avatar("芙"))
                    .trailing(ui::badge("连载中", ui::BadgeTone::Neutral))
                    .selected(true),
            )
            .child(
                ui::list_item("蓦然回首 剧场版")
                    .subtitle("ANi · 已完结")
                    .leading(ui::avatar("蓦"))
                    .trailing(ui::badge("已下载", ui::BadgeTone::Outline)),
            )
            .child(
                ui::list_item("药屋少女的呢喃")
                    .subtitle("喵萌奶茶屋 · 更新至第 12 话")
                    .leading(ui::avatar("药")),
            )
            .child(
                ui::list_item("第 01 话")
                    .subtitle("1080p · 简日 · MKV")
                    .leading(
                        ui::icon(ui::IconName::Play)
                            .size(ui::IconSize::Sm)
                            .tone(ui::IconTone::Muted),
                    )
                    .framed(true),
            ),
    )
}

/// Badges and progress bars, in their semantic tones.
fn badges() -> impl IntoElement {
    section(
        "徽标与进度",
        ui::card()
            .gap(12.0)
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(ui::badge("12 话", ui::BadgeTone::Neutral))
                    .child(ui::badge("2026 秋", ui::BadgeTone::Outline))
                    .child(ui::badge("已完成", ui::BadgeTone::Success))
                    .child(ui::badge("下载失败", ui::BadgeTone::Danger))
                    .child(ui::avatar("樱"))
                    .child(ui::avatar_icon()),
            )
            .child(ui::separator())
            .child(ui::progress(42.0, "下载中"))
            .child(ui::progress(100.0, "已完成").tone(ui::ProgressTone::Success)),
    )
}

/// The empty and loading states every list needs.
fn feedback() -> impl IntoElement {
    section(
        "反馈",
        ui::card().gap(16.0).child(ui::empty_state(
            ui::IconName::List,
            "还没有订阅",
            "在番剧详情页订阅字幕组后,新剧集会出现在这里。",
        )),
    )
}

/// Domain data rendered the way a screen does it: `bango-core` types turned
/// into interface text at this boundary.
fn domain() -> impl IntoElement {
    let bangumi = Bangumi {
        id: BangumiId::new(4111),
        title: "葬送的芙莉莲".to_owned(),
        original_title: Some("葬送のフリーレン".to_owned()),
        kind: BangumiKind::Tv,
        cover_url: None,
        broadcast_day: Some(Weekday::Fri),
        start_date: Some("2026-10-04T00:00:00".to_owned()),
        updated_at: Some("更新至第 28 话".to_owned()),
        description: None,
        seasons: vec![bango_core::Season::new(
            2026,
            bango_core::SeasonName::Autumn,
        )],
        groups: vec![SubtitleGroup {
            id: SubgroupId::new(615),
            name: "樱都字幕组".to_owned(),
            episode_count: 21,
            latest_published_at: Some("2026-11-21T18:08:27".to_owned()),
        }],
    };
    let mut card = ui::card()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(ui::text(bangumi.title.clone()).weight(ui::TextWeight::Semibold))
                .child(ui::badge(bangumi.kind.label(), ui::BadgeTone::Outline))
                .child(
                    ui::text(
                        bangumi
                            .broadcast_day
                            .map(|day| day.label())
                            .unwrap_or_default(),
                    )
                    .size(ui::TextSize::Xs)
                    .tone(ui::TextTone::Muted),
                ),
        )
        .child(ui::separator());
    for group in &bangumi.groups {
        card = card.child(
            view()
                .flex_col()
                .gap_1()
                .child(
                    ui::text(group.name.clone())
                        .size(ui::TextSize::Xs)
                        .tone(ui::TextTone::Muted),
                )
                .child(ui::text(format!(
                    "{} 话 · {}",
                    group.episode_count,
                    group.latest_published_at.as_deref().unwrap_or("")
                ))),
        );
    }
    section("领域数据", card)
}
