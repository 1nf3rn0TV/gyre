//! Printing: pictures as they are, everything else as the pages of its PDF.

use crate::jobs::{self, Finished, Job};
use anyhow::{anyhow, bail, Result};
use gyre_tools::kind::{ext_of, kind_of, Kind};
use gyre_tools::recipe::Recipe;
use gyre_tools::{pdf, pic, run, Cx, Temp};
use image::DynamicImage;
use std::path::PathBuf;
use std::sync::Arc;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::*;
use windows::Win32::UI::Controls::Dialogs::*;

/// Whether this kind of file has pages.
pub fn can(f: &std::path::Path) -> bool {
    let e = ext_of(f);
    match kind_of(f) { Kind::Image | Kind::Pdf => true, k => gyre_tools::kind::native(k, &e, "pdf") }
}

/// Windows' own window for the printer, copies and pages. `None` when it was closed.
pub fn ask(owner: HWND, files: Vec<PathBuf>) -> Result<Option<Arc<Job>>> {
    let mut d = PRINTDLGW { lStructSize: size_of::<PRINTDLGW>() as u32, hwndOwner: owner, Flags: PD_RETURNDC | PD_USEDEVMODECOPIESANDCOLLATE | PD_NOSELECTION, nFromPage: 1, nToPage: 1, nMinPage: 1, nMaxPage: 9999, nCopies: 1, ..Default::default() };
    if !unsafe { PrintDlgW(&mut d) }.as_bool() {
        return match unsafe { CommDlgExtendedError() }.0 { 0 => Ok(None), 0x1008 => Err(anyhow!("There is no printer on this PC")), _ => Err(anyhow!("Windows could not open the printer")) };
    }
    unsafe { let _ = GlobalFree(Some(d.hDevMode)); let _ = GlobalFree(Some(d.hDevNames)); }
    let pages = (d.Flags & PD_PAGENUMS != PRINTDLGEX_FLAGS(0)).then_some((d.nFromPage as usize, d.nToPage as usize));
    let dc = d.hDC.0 as usize;
    let name = jobs::title(&files);
    Ok(Some(jobs::quick(&name, "to the printer", files, move |j| {
        let n = send(HDC(dc as _), &j.files, pages, None, j)?;
        Ok(Finished { title: "Printed".into(), note: if n == 1 { "1 page".into() } else { format!("{n} pages") }, files: vec![] })
    })))
}

/// Draw every page on the printer. `to` prints into a file, for printers that make one.
pub fn send(dc: HDC, files: &[PathBuf], pages: Option<(usize, usize)>, to: Option<&str>, job: &Job) -> Result<usize> {
    struct Dc(HDC, bool);
    impl Drop for Dc {
        fn drop(&mut self) { unsafe { if self.1 { AbortDoc(self.0); } let _ = DeleteDC(self.0); } }
    }
    let mut dc = Dc(dc, false);
    let (name, out) = (HSTRING::from(format!("Gyre, {}", job.title)), to.map(HSTRING::from));
    let info = DOCINFOW { cbSize: size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(name.as_ptr()), lpszOutput: out.as_ref().map_or(PCWSTR::null(), |o| PCWSTR(o.as_ptr())), ..Default::default() };
    if unsafe { StartDocW(dc.0, &info) } <= 0 { bail!("The printer did not take the page") }
    dc.1 = true;
    let dpi = (unsafe { GetDeviceCaps(Some(dc.0), LOGPIXELSX) } as f32).clamp(72.0, 300.0);
    let mut n = 0;
    let mut seen = 0;
    let cx = job.cx(&|_| {});
    let h = dc.0;
    let mut page = |img: &DynamicImage| -> Result<()> {
        seen += 1;
        if pages.is_some_and(|(a, b)| seen < a || seen > b) { return Ok(()); }
        draw(h, img)?;
        n += 1;
        Ok(())
    };
    for f in files {
        cx.go_on()?;
        if kind_of(f) == Kind::Image { page(&run::open_picture(f, cx)?)?; continue; }
        let t = Temp::new()?;
        let p = if kind_of(f) == Kind::Pdf { f.clone() } else { run::run(std::slice::from_ref(f), &Recipe::parse("to pdf")?, &t.0, "", cx)?.files.into_iter().next().ok_or_else(|| anyhow!("This file has no pages"))? };
        pdf::draw(&p, &job.password, dpi, Cx { say: &|_| {}, cancel: &job.cancel }, &mut |_, _, img| page(&img))?;
    }
    if n == 0 { bail!("These pages do not exist") }
    dc.1 = false;
    if unsafe { EndDoc(dc.0) } <= 0 { bail!("The printer stopped") }
    Ok(n)
}

/// One picture on one sheet, as large as fits, turned when that uses the paper better.
fn draw(dc: HDC, img: &DynamicImage) -> Result<()> {
    let cap = |c| unsafe { GetDeviceCaps(Some(dc), c) };
    let (w, h) = (cap(HORZRES), cap(VERTRES));
    if w <= 0 || h <= 0 { bail!("The printer did not say how large its paper is") }
    let img = if (img.width() > img.height()) != (w > h) { img.rotate90() } else { img.clone() };
    let px = pic::over_white(&img);
    let k = (w as f32 / px.width() as f32).min(h as f32 / px.height() as f32);
    let (dw, dh) = ((px.width() as f32 * k) as i32, (px.height() as f32 * k) as i32);
    let line = (px.width() as usize * 3).div_ceil(4) * 4;
    let mut b = vec![0u8; line * px.height() as usize];
    for (y, r) in px.rows().enumerate() { for (x, c) in r.enumerate() { let i = y * line + x * 3; b[i..i + 3].copy_from_slice(&[c[2], c[1], c[0]]); } }
    let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: px.width() as i32, biHeight: -(px.height() as i32), biPlanes: 1, biBitCount: 24, ..Default::default() }, ..Default::default() };
    unsafe {
        if StartPage(dc) <= 0 { bail!("The printer did not take the page") }
        SetStretchBltMode(dc, HALFTONE);
        let ok = StretchDIBits(dc, (w - dw) / 2, (h - dh) / 2, dw, dh, 0, 0, px.width() as i32, px.height() as i32, Some(b.as_ptr() as _), &head, DIB_RGB_COLORS, SRCCOPY);
        if ok == 0 || EndPage(dc) <= 0 { bail!("The printer did not take the page") }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;

    /// Prints into a file with the printer every Windows has. Nothing comes out of a real one.
    #[test]
    #[ignore = "needs the printer called Microsoft Print to PDF"]
    fn pages_arrive_on_paper() {
        let d = std::env::temp_dir().join(format!("gyre-paper-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (a, b, out) = (d.join("a.png"), d.join("b.txt"), d.join("out.pdf"));
        image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([x as u8, y as u8, 90])).save(&a).unwrap();
        std::fs::write(&b, "Hello paper").unwrap();
        let dc = unsafe { CreateDCW(w!("WINSPOOL"), w!("Microsoft Print to PDF"), None, None) };
        assert!(!dc.is_invalid());
        let (to, dc) = (out.display().to_string(), dc.0 as usize);
        let j = jobs::quick("paper", "", vec![a, b], move |j| { send(HDC(dc as _), &j.files, None, Some(&to), j).map(|n| Finished { note: n.to_string(), ..Default::default() }) });
        let end = loop { if let Some(e) = j.look(|s| s.end.clone()) { break e; } std::thread::sleep(std::time::Duration::from_millis(30)); };
        assert_eq!(end.unwrap().note, "2");
        assert_eq!(pdf::facts(&out, "").unwrap()[0].1, "2");
        std::fs::remove_dir_all(d).unwrap();
    }
}
