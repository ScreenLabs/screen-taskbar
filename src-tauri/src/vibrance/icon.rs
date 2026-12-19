use std::path::Path;

use base64::Engine;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP};
use windows::Win32::UI::Shell::SHDefExtractIconW;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GCLP_HICON, GetClassLongPtrW, GetIconInfo, HICON, ICONINFO};
use windows::core::HSTRING;

const SIZE: u32 = 48;
const MAX_SIZE: i32 = 256;

pub fn of_file(path: &Path) -> Option<String> {
    let mut icon = HICON::default();
    unsafe {
        SHDefExtractIconW(&HSTRING::from(path), 0, 0, Some(&mut icon), None, SIZE).ok().ok()?;
        if icon.is_invalid() {
            return None;
        }
        let url = data_url(icon);
        let _ = DestroyIcon(icon);
        url
    }
}

pub fn of_window(window: isize) -> Option<String> {
    let icon = unsafe { GetClassLongPtrW(HWND(window as *mut _), GCLP_HICON) };
    (icon != 0).then(|| data_url(HICON(icon as *mut _))).flatten()
}

fn data_url(icon: HICON) -> Option<String> {
    let mut info = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut info) }.ok()?;
    let image = pixels(info.hbmColor).zip(pixels(info.hbmMask));
    for bitmap in [info.hbmColor, info.hbmMask] {
        let _ = unsafe { DeleteObject(bitmap.into()) };
    }
    let ((width, height, color), (_, _, mask)) = image?;
    let png = encode(width, height, &rgba(&color, &mask))?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

fn pixels(bitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut shape = BITMAP::default();
    unsafe {
        if GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut shape).cast())) == 0 {
            return None;
        }
        let (width, height) = (shape.bmWidth, shape.bmHeight);
        if !(1..=MAX_SIZE).contains(&width) || !(1..=MAX_SIZE).contains(&height) {
            return None;
        }
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut layout = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bytes = vec![0u8; (width * height * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let lines = GetDIBits(dc, bitmap, 0, height as u32, Some(bytes.as_mut_ptr().cast()), &mut layout, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        (lines == height).then_some((width as u32, height as u32, bytes))
    }
}

fn rgba(color: &[u8], mask: &[u8]) -> Vec<u8> {
    let has_alpha = color.chunks_exact(4).any(|pixel| pixel[3] != 0);
    let pixels = color.chunks_exact(4).zip(mask.chunks_exact(4));
    pixels.flat_map(|(pixel, mask)| [pixel[2], pixel[1], pixel[0], if has_alpha { pixel[3] } else { 255 - mask[0] }]).collect()
}

fn encode(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(rgba).ok()?;
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_icons_take_transparency_from_the_mask() {
        let color = [1, 2, 3, 0, 4, 5, 6, 0];
        assert_eq!(rgba(&color, &[0, 0, 0, 0, 255, 255, 255, 0]), [3, 2, 1, 255, 6, 5, 4, 0]);
        assert_eq!(rgba(&[1, 2, 3, 128], &[255, 255, 255, 0]), [3, 2, 1, 128]);
    }

    #[test]
    fn windows_programs_have_an_icon() {
        let icon = of_file(Path::new(r"C:\Windows\explorer.exe")).unwrap();
        assert!(icon.starts_with("data:image/png;base64,iVBOR"));
        assert_eq!(of_file(Path::new(r"C:\nao\existe.exe")), None);
    }
}
