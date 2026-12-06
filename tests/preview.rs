//! Renders app frames with the CPU renderer. Set KINTREE_PREVIEW=/path/prefix
//! (and optionally KINTREE_ROUTES="view=tree,view=fan" and KINTREE_SIZE=1440x900).
use kintree::software::{render_app_frame, Raster};

#[test]
fn preview() {
    let Ok(prefix) = std::env::var("KINTREE_PREVIEW") else { return };
    let routes = std::env::var("KINTREE_ROUTES").unwrap_or_else(|_| "view=tree".into());
    let size = std::env::var("KINTREE_SIZE").unwrap_or_else(|_| "1440x900".into());
    let (w, h) = size.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).unwrap();
    for (i, route) in routes.split(',').enumerate() {
        let ctx = egui::Context::default();
        let mut app = kintree::KintreeApp::new_with(&ctx, None);
        app.apply_route(route);
        let mut r = Raster::new();
        let t = std::time::Instant::now();
        render_app_frame(&ctx, &mut app, w, h, &mut r, 12);
        println!("{route}: 12 frames in {:?}", t.elapsed());
        let mut bytes = vec![];
        r.to_rgba8(&mut bytes);
        std::fs::write(format!("{prefix}{i}_{w}x{h}.rgba"), &bytes).unwrap();
    }
}
