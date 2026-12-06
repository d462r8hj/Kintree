//! Optional: set KINTREE_TEST_GRAMPS / KINTREE_TEST_GED to real files.
use kintree::*;

#[test]
fn real_gramps_file() {
    let Ok(path) = std::env::var("KINTREE_TEST_GRAMPS") else {
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    let db = gramps_xml::import_bytes(&bytes).unwrap();
    println!("people {} families {} events {} places {} sources {} citations {} notes {} media {} repos {} tags {}",
        db.people.len(), db.families.len(), db.events.len(), db.places.len(), db.sources.len(), db.citations.len(), db.notes.len(), db.media.len(), db.repositories.len(), db.tags.len());
    let xml = gramps_xml::export_string(&db);
    let mut back = gramps_xml::import_str(&xml).unwrap();
    back.seq = db.seq;
    assert_eq!(back, db);
    let ged = gedcom::export_string(&db);
    let g = gedcom::import_str(&ged).unwrap();
    println!(
        "gedcom roundtrip people {} families {}",
        g.people.len(),
        g.families.len()
    );
    assert_eq!(g.people.len(), db.people.len());
    let p = db.people.values().next().unwrap();
    println!(
        "first: {} {} {}",
        p.name.full(),
        db.lifespan(p),
        db.birth(p).map(|e| e.date.display()).unwrap_or_default()
    );
}

#[test]
fn real_ged_file() {
    let Ok(path) = std::env::var("KINTREE_TEST_GED") else {
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    let db = gedcom::import_bytes(&bytes).unwrap();
    println!(
        "GED people {} families {} events {} places {} sources {}",
        db.people.len(),
        db.families.len(),
        db.events.len(),
        db.places.len(),
        db.sources.len()
    );
    for p in db.people_sorted().iter().take(5) {
        println!(
            "  {} {} {}",
            p.name.full(),
            db.lifespan(p),
            db.birth(p)
                .and_then(|e| e.place.clone())
                .map(|h| db.place_title(&h))
                .unwrap_or_default()
        );
    }
    let xml = gramps_xml::export_string(&db);
    let mut back = gramps_xml::import_str(&xml).unwrap();
    back.seq = db.seq;
    assert_eq!(back, db);
}
