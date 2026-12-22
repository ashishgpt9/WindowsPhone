mod description;
mod details;
mod registration;
mod state;

pub use registration::registration;

use ferroui_base::layout::{HorizontalAlignment as H, Orientation, VerticalAlignment as V};
use ferroui_view::prelude::*;
use phone_controls::{input, pivot, Icon};
use ferroui_base::media::{FontWeight, TextWrapping};
use phone_sdk::{
    common::*,
    host::platform::{HostFeature, PlatformRequest},
    session::Session,
    AppCategory, AppManifest,
};
use phone_state::{HostRequest, PhoneViewModel};
use state::StoreSession;
use std::rc::Rc;

/// Android's own catalog, when the host reports it among the installed apps.
const ANDROID_STORE: &str = "com.android.vending";

fn promo(
    title: &str,
    subtitle: &str,
    glyph: Icon,
    color: &str,
    height: f64,
    action: impl Fn() + 'static,
) -> Element {
    let small = height < 150.0;
    rsx! {Button{class:"phone-tile",height:height,padding:0.0,background:color,automation_properties_name:title.to_owned(),
        horizontal_alignment:H::Stretch,horizontal_content_alignment:H::Stretch,vertical_content_alignment:V::Stretch,
        with:|button|phone_controls::attach_press_tilt(button,||true),
        on_click:move |_|action(),
        Grid{background:color,clip_to_bounds:true,
            Border{margin:(0.0,14.0,16.0,0.0),horizontal_alignment:H::Right,vertical_alignment:V::Top,
                {phone_controls::icon(glyph,if small{38.0}else{76.0},"White")}}
            StackPanel{margin:(14.0,0.0,14.0,12.0),spacing:2.0,vertical_alignment:V::Bottom,
                TextBlock{text:title.to_owned(),font_size:if small{21.0}else{32.0},foreground:"White",font_weight:FontWeight::Light,text_wrapping:TextWrapping::Wrap}
                if !subtitle.is_empty(){TextBlock{text:subtitle.to_owned(),font_size:15.0,foreground:"White",text_wrapping:TextWrapping::Wrap}}
            }
        }
    }}
}

fn heading(label: &str) -> Element {
    rsx! {TextBlock{text:label.to_owned(),font_size:32.0,font_weight:FontWeight::Light,margin:(20.0,22.0,20.0,8.0)}}
}

fn app_row(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, app: AppManifest) -> Element {
    let state = ui.state::<StoreSession>();
    let status = if enabled(vm, &app) {
        "installed"
    } else if app.builtin.is_some() {
        "free"
    } else {
        "disabled"
    };
    rsx! {Button{class:"phone-row",padding:(20.0,9.0),min_height:85.0,automation_properties_name:app.title,
        on_click:move |_|state.selected.set(Some(app.id.into())),
        Grid{column_definitions:"70,*",column_spacing:16.0,
            {square(vm,&app,70.0)}
            StackPanel{Grid.column:1,spacing:3.0,vertical_alignment:V::Center,
                {text(app.title,24.0)}{muted(status,15.0)}
            }
        }
    }}
}

pub fn view(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    let selected = ui.state::<StoreSession>().selected.get();
    if let Some(app) = selected
        .as_deref()
        .and_then(|id| ui.registry().by_id(id).map(|app| app.manifest))
    {
        return details::view(vm, ui, app);
    }
    let section = ui.pivot.get().min(2);
    let query = ui.query.get().trim().to_lowercase();
    let mut manifests = ui
        .app_manifests()
        .into_iter()
        .filter(|app| app.listed)
        .collect::<Vec<_>>();
    manifests.sort_by_key(|app| app.title.to_lowercase());

    let mut tabs = stack_panel()
        .orientation(Orientation::Horizontal)
        .margin((20.0, 0.0));
    for (index, label) in ["featured", "apps", "games"].iter().enumerate() {
        let state = ui.pivot;
        tabs = tabs.child(pivot(label, section == index, move || state.set(index)));
    }
    let mut body = stack_panel().child(tabs).child(
        input("Search apps")
            .name("StoreSearch")
            .text(ui.query.two_way())
            .margin((20.0, 12.0)),
    );
    let shown = manifests
        .iter()
        .filter(|app| app.title.to_lowercase().contains(&query))
        .filter(|app| {
            !query.is_empty()
                || match section {
                    0 => !enabled(&vm, app),
                    1 => app.category != AppCategory::Game,
                    _ => app.category == AppCategory::Game,
                }
        })
        .cloned()
        .collect::<Vec<_>>();
    if section == 0 && query.is_empty() {
        let color = accent(&vm);
        let store = vm
            .device_applications()
            .into_iter()
            .find(|app| app.id.contains(ANDROID_STORE));
        if let Some(store) = store {
            let model = vm.clone();
            body = body.child(rsx! {Border{margin:(20.0,4.0,20.0,8.0),{promo(
                "get more apps",
                "Browse and install Android apps from Google Play",
                Icon::Store,
                &color,
                210.0,
                move || model.request(HostRequest::Platform {
                    request: PlatformRequest::LaunchApplication { id: store.id.clone() },
                }),
            )}}});
        }
        let (apps, games) = (ui.pivot, ui.pivot);
        body = body.child(rsx! {Grid{column_definitions:"*,*",column_spacing:8.0,margin:(20.0,0.0,20.0,0.0),
            {promo("apps","",Icon::List,&color,130.0,move ||apps.set(1))}
            Border{Grid.column:1,{promo("games","",Icon::Games,"#108A15",130.0,move ||games.set(2))}}
        }});
        if !shown.is_empty() {
            body = body.child(heading("ready to add"));
        }
    } else if shown.is_empty() {
        body = body.child(empty("no results", "Try a different app name."));
    }
    for app in shown {
        body = body.child(app_row(&vm, &ui, app));
    }
    let content = page("store", scroll(body.into()), Element::Empty);
    let catalog = vm
        .platform_state()
        .supports(HostFeature::InstalledApps)
        && !vm.is_preview_snapshot()
        && vm.device_applications().is_empty();
    rsx! {Border{name:"StorePage",
        on_loaded:move |_|if catalog {vm.request(HostRequest::Platform{request:PlatformRequest::ListApplications})},
        {content}
    }}
}

pub(crate) fn enabled(vm: &PhoneViewModel, app: &AppManifest) -> bool {
    app.builtin.map_or_else(
        || vm.extension_enabled(app.id),
        |id| vm.data().installed.contains(&id),
    )
}

pub(crate) fn square(vm: &PhoneViewModel, app: &AppManifest, size: f64) -> Element {
    if let Some(id) = app.builtin {
        return app_square(id, size, &accent(vm));
    }
    let color = if app.accent.is_empty() {
        accent(vm)
    } else {
        app.accent.into()
    };
    rsx! {Border{width:size,height:size,background:color.as_str(),{phone_controls::icon(app.icon,size*0.56,"White")}}}
}
