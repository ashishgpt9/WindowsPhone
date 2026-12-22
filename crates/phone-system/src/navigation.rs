use crate::{common, session::Session};
use ferroui_base::Ref;
use ferroui_base::animation::easings::CubicEaseOut;
use ferroui_base::animation::{DoubleTransition, ITransition, SignedDuration, Transitions};
use ferroui_base::input::HoldingState;
use ferroui_base::layout::{HorizontalAlignment as H, VerticalAlignment as V};
use ferroui_base::media::{FontWeight, Rotate3DTransform};
use ferroui_view::prelude::*;
use phone_controls::{Icon, icon};
use phone_state::PhoneViewModel;
use std::rc::Rc;

pub fn status(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    let color = common::fg(&vm);
    status_with_color(vm, ui, &color)
}

pub(crate) fn status_with_color(vm: Rc<PhoneViewModel>, ui: Rc<Session>, color: &str) -> Element {
    let data = vm.data();
    let mut wifi = data.settings.wi_fi;
    let mut flight = data.settings.airplane;
    drop(data);
    if vm
        .platform_state()
        .supports(phone_sdk::host::platform::HostFeature::HardwareControls)
    {
        use phone_sdk::host::platform::{ControlValue, DeviceControl};
        let device = vm.device_state();
        wifi = matches!(
            device
                .snapshot
                .control(DeviceControl::Wifi)
                .map(|v| &v.value),
            Some(ControlValue::Toggle(true))
        );
        flight = matches!(
            device
                .snapshot
                .control(DeviceControl::Airplane)
                .map(|v| &v.value),
            Some(ControlValue::Toggle(true))
        );
    }
    let color = color.to_owned();
    rsx! {Button{name:"StatusBar",class:"phone-flat",height:26.0,horizontal_alignment:H::Stretch,horizontal_content_alignment:H::Stretch,
        automation_properties_name:"Open action center",on_click:move |_|{ui.notification_peek.set(false);ui.notification_open.set(true);},
        Grid{column_definitions:"Auto,Auto,Auto,*,Auto",column_spacing:7.0,margin:(15.0,3.0),
            {icon(if flight{Icon::Airplane}else{Icon::Signal},14.0,&color)}
            Border{Grid.column:1,if wifi{{icon(Icon::Wifi,14.0,&color)}}}
            Border{Grid.column:2,{battery(&vm,&color)}}
            TextBlock{Grid.column:4,text:common::clock(&vm),font_size:13.0,font_weight:FontWeight::SemiBold,foreground:color.as_str(),vertical_alignment:V::Center}
        }
    }}
}
pub fn battery(vm: &PhoneViewModel, color: &str) -> Element {
    let environment = vm.environment();
    let level = environment.battery_percent;
    let label = level
        .map(|level| {
            format!(
                "Battery {level}%{}",
                if environment.charging == Some(true) {
                    ", charging"
                } else {
                    ""
                }
            )
        })
        .unwrap_or_else(|| "Battery status unavailable".into());
    rsx! {Grid{width:19.0,height:12.0,column_definitions:"17,2",automation_properties_name:label,
        Border{height:10.0,border_brush:color,border_thickness:1.0,vertical_alignment:V::Center,
            if let Some(level)=level {Border{height:6.0,width:13.0*f64::from(level)/100.0,background:if vm.data().settings.battery_saver || environment.power_saver==Some(true){"#F0A30A"}else{color},horizontal_alignment:H::Left,margin:(1.0,0.0)}}
        }
        Border{Grid.column:1,height:4.0,background:color,vertical_alignment:V::Center}
    }}
}
/// Each key turns once around its own axis when it is used.
struct KeySpin {
    keys: [Ref<Rotate3DTransform>; 3],
}
impl Default for KeySpin {
    fn default() -> Self {
        Self {
            keys: std::array::from_fn(|_| {
                let transform = Rotate3DTransform::new();
                transform.set_depth(300.0);
                let turn = DoubleTransition::with_property(
                    Rotate3DTransform::angle_y_property().as_property(),
                    SignedDuration::from_seconds(0.45),
                );
                turn.set_easing(CubicEaseOut::new());
                transform.enable_transitions();
                transform.set_transitions(Some(Transitions::from_items([
                    Rc::<dyn ITransition>::from(turn),
                ])));
                transform
            }),
        }
    }
}
impl KeySpin {
    fn turn(&self, key: usize) {
        if phone_controls::motion_enabled() {
            let transform = &self.keys[key];
            // Whole turns only, so an interrupted turn still ends face-on.
            let turns = (transform.angle_y() / 360.0).round() + 1.0;
            transform.set_angle_y(turns * 360.0);
        }
    }
}

fn home_glyph(color: &str) -> Element {
    rsx! {Border{width:21.0,height:21.0,corner_radius:10.5,border_brush:color,border_thickness:2.0,is_hit_test_visible:false}}
}

fn recents_glyph(color: &str, background: &str) -> Element {
    rsx! {Grid{width:23.0,height:23.0,is_hit_test_visible:false,
        Border{width:16.0,height:16.0,border_brush:color,border_thickness:2.0,horizontal_alignment:H::Right,vertical_alignment:V::Top}
        Border{width:16.0,height:16.0,border_brush:color,border_thickness:2.0,background:background,horizontal_alignment:H::Left,vertical_alignment:V::Bottom}
    }}
}

/// Back, Home and open apps. Search lives in the app list.
pub fn bar(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    let back = vm.clone();
    let home = vm.clone();
    let hold = ui.clone();
    let hold_vm = vm.clone();
    let context = ui.clone();
    let context_vm = vm.clone();
    let recent = ui.clone();
    let recent_vm = vm.clone();
    let spin = ui.state::<KeySpin>();
    let (back_spin, home_spin, recent_spin) = (spin.clone(), spin.clone(), spin.clone());
    let color = common::fg(&vm);
    let background = common::bg(&vm);
    let alarm = ui
        .state::<phone_alarm_service::AlarmState>()
        .active
        .get()
        .is_some();
    let placement = phone_controls::application_bar_placement();
    let side = placement != phone_controls::ApplicationBarPlacement::Bottom;
    let left = placement == phone_controls::ApplicationBarPlacement::Left;
    rsx! {Grid{name:"PhoneNavigationBar",background:background.as_str(),
        column_definitions:if side {"*"} else {"*,*,*"},
        row_definitions:if side {"*,*,*"} else {"*"},
        height:if side {f64::NAN} else {54.0},width:if side {54.0} else {f64::NAN},
        Button{name:"HardwareBack",Grid.row:if side && !left {2} else {0},class:"phone-flat",automation_properties_name:"Back",horizontal_alignment:H::Stretch,vertical_alignment:V::Stretch,horizontal_content_alignment:H::Center,
            on_click:move |_|{back_spin.turn(0);crate::back(&back);},
            on_holding:move |e|if e.holding_state()==HoldingState::Started && crate::hardware_input::can_navigate(&hold_vm,&hold){hold.switcher_open.set(true);e.set_handled(true);},
            on_context_requested:move |e|{if crate::hardware_input::can_navigate(&context_vm,&context){context.switcher_open.set(true);}e.set_handled(true);},
            Border{render_transform:Some(spin.keys[0].clone().into()),{icon(Icon::Back,23.0,&color)}}},
        Button{name:"HardwareStart",Grid.column:if side {0} else {1},Grid.row:if side {1} else {0},class:"phone-flat",automation_properties_name:"Start",horizontal_alignment:H::Stretch,vertical_alignment:V::Stretch,horizontal_content_alignment:H::Center,
            is_enabled:!alarm,on_click:move |_|{home_spin.turn(1);crate::home(&home);},
            Border{render_transform:Some(spin.keys[1].clone().into()),{home_glyph(&color)}}},
        Button{name:"HardwareRecents",Grid.column:if side {0} else {2},Grid.row:if side && left {2} else {0},class:"phone-flat",automation_properties_name:"Open apps",horizontal_alignment:H::Stretch,vertical_alignment:V::Stretch,horizontal_content_alignment:H::Center,
            is_enabled:!alarm,on_click:move |_|{
                recent_spin.turn(2);
                if crate::hardware_input::can_navigate(&recent_vm,&recent){recent.switcher_open.update(|open|*open=!*open);}
            },
            Border{render_transform:Some(spin.keys[2].clone().into()),{recents_glyph(&color,&background)}}}
    }}
}
pub fn lock(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    crate::lockscreen::view(vm, ui)
}
mod switcher;
pub use switcher::view as switcher;
