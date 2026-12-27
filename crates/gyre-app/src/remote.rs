//! The media keys of the keyboard, and what Windows shows while something plays.

use anyhow::Result;
use windows::core::{h, HSTRING};
use windows::Foundation::TypedEventHandler;
use windows::Media::{MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls, SystemMediaTransportControlsButton as Button};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub struct Remote(SystemMediaTransportControls, i64);

impl Remote {
    /// The keys arrive in the window like any other key.
    pub fn new(hwnd: HWND, title: &str) -> Result<Remote> {
        let maker = windows::core::factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
        let c: SystemMediaTransportControls = unsafe { maker.GetForWindow(hwnd)? };
        for on in [c.SetIsPlayEnabled(true), c.SetIsPauseEnabled(true), c.SetIsNextEnabled(true), c.SetIsPreviousEnabled(true), c.SetIsStopEnabled(true)] { on?; }
        let to = hwnd.0 as isize;
        let token = c.ButtonPressed(&TypedEventHandler::new(move |_, e: windows::core::Ref<windows::Media::SystemMediaTransportControlsButtonPressedEventArgs>| {
            let key = match e.ok()?.Button()? {
                Button::Play | Button::Pause => VK_MEDIA_PLAY_PAUSE,
                Button::Next => VK_MEDIA_NEXT_TRACK,
                Button::Previous => VK_MEDIA_PREV_TRACK,
                Button::Stop => VK_MEDIA_STOP,
                _ => return Ok(()),
            };
            crate::app::hand(crate::app::Event::Heard(to, crate::ui::Heard::Key(key.0)));
            Ok(())
        }))?;
        let r = Remote(c, token);
        let _ = r.name(title);
        Ok(r)
    }
    pub fn name(&self, title: &str) -> Result<()> {
        let d = self.0.DisplayUpdater()?;
        d.SetType(MediaPlaybackType::Video)?;
        d.VideoProperties()?.SetTitle(&HSTRING::from(title))?;
        d.VideoProperties()?.SetSubtitle(h!("Gyre"))?;
        d.Update()?;
        Ok(())
    }
    pub fn playing(&self, on: bool) {
        let _ = self.0.SetPlaybackStatus(if on { MediaPlaybackStatus::Playing } else { MediaPlaybackStatus::Paused });
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        let _ = self.0.RemoveButtonPressed(self.1);
        let _ = self.0.SetIsEnabled(false);
    }
}
