//! Renders the pages with mock data to PNG files (2x) for design review on a desktop.
//! Usage: screen-preview <sans.ttf> <digits.ttf> <out dir>

use openu60_screen::gfx::{Canvas, Fonts};
use openu60_screen::{model::Status, pages, wallpaper};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let fonts = Fonts::load(&std::fs::read(&a[1]).unwrap(), &std::fs::read(&a[2]).unwrap()).unwrap();
    let out = std::path::PathBuf::from(&a[3]);
    std::fs::create_dir_all(&out).unwrap();
    let wall = match std::env::var("THEME").as_deref() { Ok("space") => wallpaper::space(), Ok("aurora") => wallpaper::aurora(), _ => wallpaper::earth() };
    let s = Status::mock();
    let pages: Vec<(&str, Box<dyn Fn(&mut Canvas)>)> = vec![
        ("1-cover", Box::new(|c: &mut Canvas| { pages::cover::draw(c, &s); })),
        ("2-network", Box::new(|c: &mut Canvas| { pages::network::draw(c, &s, 0, 5); })),
                ("2b-sms", Box::new(|c: &mut Canvas| { pages::sms::draw(c, &s, None, 0, 1, 5); })),
        ("2c-sms-thread", Box::new(|c: &mut Canvas| { pages::sms::draw(c, &s, Some(pages::Sub::Sms(pages::sms::thread_key("+61 412 345 678"))), 0, 1, 5); })),
        ("2d-sms-long", Box::new(|c: &mut Canvas| { pages::sms::draw(c, &s, Some(pages::Sub::Sms(pages::sms::thread_key("10086"))), 0, 1, 5); })),
        ("3-wifi", Box::new(|c: &mut Canvas| { pages::wifi::draw(c, &s, 2, 5); })),
        ("4-charge", Box::new(|c: &mut Canvas| { pages::charge::draw(c, &s, 3, 5); })),
        ("6-settings", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), None, 4, 5); })),
        ("6b-appearance", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Appearance), 4, 5); })),
        ("6c-display", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Display), 4, 5); })),
        ("6d-advanced", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Advanced), 4, 5); })),
        ("7-usb-prompt", Box::new(|c: &mut Canvas| { pages::usb::draw(c, &s); })),
        ("6f-usb", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Usb), 4, 5); })),
        ("6e-time", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Time), 4, 5); })),
        ("6f-time-manual", Box::new(|c: &mut Canvas| {
            let mut m = s.clone();
            m.clock.manual = true;
            m.clock.source = "manual".into();
            m.clock.offset_min = 480;
            m.clock.zone = "UTC+08:00".into();
            pages::more::draw(c, &m, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Time), 4, 5);
        })),
    ];
    for (name, draw) in pages {
        let mut c = Canvas::new(&fonts);
        c.pm.draw_pixmap(0, 0, wall.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        draw(&mut c);
        // 2x nearest-neighbour upscale so the preview shows real pixels.
        let mut big = tiny_skia::Pixmap::new(640, 960).unwrap();
        big.draw_pixmap(0, 0, c.pm.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Nearest, ..Default::default() }, tiny_skia::Transform::from_scale(2.0, 2.0), None);
        big.save_png(out.join(format!("{name}.png"))).unwrap();
    }
    println!("ok");
}
