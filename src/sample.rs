//! A small fictional sample family so the app has something to show.

use crate::date::Date;
use crate::model::*;

pub fn sample_database() -> Database {
    let mut db = Database::default();
    db.seq = 1000;
    db.header.title = "Familie Brandt".into();
    db.header.researcher = "Beispiel".into();

    // places
    let de = db.add_place("Deutschland", "Country", "51.1657", "10.4515", None);
    let by = db.add_place("Bayern", "State", "48.7904", "11.4979", Some(de.clone()));
    let hh = db.add_place("Hamburg", "City", "53.5511", "9.9937", Some(de.clone()));
    let nrw = db.add_place(
        "Nordrhein-Westfalen",
        "State",
        "51.4332",
        "7.6616",
        Some(de.clone()),
    );
    let bw = db.add_place(
        "Baden-Württemberg",
        "State",
        "48.6616",
        "9.3501",
        Some(de.clone()),
    );
    let sn = db.add_place("Sachsen", "State", "51.1045", "13.2017", Some(de.clone()));
    let munich = db.add_place("München", "City", "48.1374", "11.5755", Some(by.clone()));
    let regensburg = db.add_place("Regensburg", "City", "49.0134", "12.1016", Some(by.clone()));
    let passau = db.add_place("Passau", "City", "48.5665", "13.4312", Some(by.clone()));
    let koeln = db.add_place("Köln", "City", "50.9375", "6.9603", Some(nrw.clone()));
    let muenster = db.add_place("Münster", "City", "51.9607", "7.6261", Some(nrw.clone()));
    let stuttgart = db.add_place("Stuttgart", "City", "48.7758", "9.1829", Some(bw.clone()));
    let tuebingen = db.add_place("Tübingen", "City", "48.5216", "9.0576", Some(bw.clone()));
    let dresden = db.add_place("Dresden", "City", "51.0504", "13.7373", Some(sn.clone()));
    let leipzig = db.add_place("Leipzig", "City", "51.3397", "12.3731", Some(sn.clone()));
    let us = db.add_place("Vereinigte Staaten", "Country", "39.8283", "-98.5795", None);
    let ny = db.add_place("New York", "City", "40.7128", "-74.0060", Some(us.clone()));

    let repo = db.add_repository("Diözesanarchiv Regensburg", "Archive");
    let s_kb = db.add_source(
        "Kirchenbuch St. Emmeram, Taufen 1820–1870",
        "Pfarramt St. Emmeram",
    );
    if let Some(s) = db.sources.get_mut(&s_kb) {
        s.repo_refs.push(RepoRef {
            hlink: repo.clone(),
            medium: "Book".into(),
            callno: "KB 12/3".into(),
        });
    }
    let s_sta = db.add_source(
        "Standesamt München, Heiratsregister 1890–1920",
        "Standesamt München",
    );
    let s_census = db.add_source("Familienbuch der Familie Brandt", "Margarete Brandt");

    struct P<'a> {
        first: &'a str,
        sur: &'a str,
        g: Gender,
        birth: Option<(Date, Handle)>,
        death: Option<(Date, Handle)>,
        occ: Option<&'a str>,
    }
    let mk = |db: &mut Database, p: P| -> Handle {
        let h = db.add_person(p.first, p.sur, p.g);
        if let Some((d, pl)) = p.birth {
            db.add_person_event(&h, "Birth", d, Some(pl));
        }
        if let Some((d, pl)) = p.death {
            db.add_person_event(&h, "Death", d, Some(pl));
        }
        if let Some(o) = p.occ {
            let e = db.add_person_event(&h, "Occupation", Date::default(), None);
            if let Some(ev) = db.events.get_mut(&e) {
                ev.description = o.into();
            }
        }
        h
    };
    use Gender::*;
    let d = Date::exact;
    let a = Date::about;

    // generation 1 (great-great-grandparents)
    let g1a = mk(
        &mut db,
        P {
            first: "Johann Georg",
            sur: "Brandt",
            g: Male,
            birth: Some((d(1821, 4, 2), regensburg.clone())),
            death: Some((d(1889, 11, 19), regensburg.clone())),
            occ: Some("Schmiedemeister"),
        },
    );
    let g1b = mk(
        &mut db,
        P {
            first: "Maria Anna",
            sur: "Huber",
            g: Female,
            birth: Some((d(1826, 7, 15), passau.clone())),
            death: Some((a(1895), regensburg.clone())),
            occ: None,
        },
    );
    let g1c = mk(
        &mut db,
        P {
            first: "Friedrich",
            sur: "Lorenz",
            g: Male,
            birth: Some((d(1830, 1, 8), koeln.clone())),
            death: Some((d(1901, 3, 3), koeln.clone())),
            occ: Some("Kaufmann"),
        },
    );
    let g1d = mk(
        &mut db,
        P {
            first: "Elisabeth",
            sur: "Wagner",
            g: Female,
            birth: Some((d(1834, 9, 23), muenster.clone())),
            death: Some((d(1910, 5, 1), koeln.clone())),
            occ: None,
        },
    );
    let g1e = mk(
        &mut db,
        P {
            first: "Karl",
            sur: "Seidel",
            g: Male,
            birth: Some((a(1828), dresden.clone())),
            death: Some((d(1880, 8, 30), dresden.clone())),
            occ: Some("Lehrer"),
        },
    );
    let g1f = mk(
        &mut db,
        P {
            first: "Henriette",
            sur: "Krause",
            g: Female,
            birth: Some((d(1832, 2, 11), leipzig.clone())),
            death: Some((d(1899, 12, 24), dresden.clone())),
            occ: None,
        },
    );
    let g1g = mk(
        &mut db,
        P {
            first: "Gottlieb",
            sur: "Maier",
            g: Male,
            birth: Some((d(1829, 6, 6), tuebingen.clone())),
            death: Some((d(1892, 1, 17), stuttgart.clone())),
            occ: Some("Weingärtner"),
        },
    );
    let g1h = mk(
        &mut db,
        P {
            first: "Christiane",
            sur: "Bauer",
            g: Female,
            birth: Some((d(1833, 10, 3), stuttgart.clone())),
            death: Some((d(1904, 4, 9), stuttgart.clone())),
            occ: None,
        },
    );

    // generation 2
    let g2a = mk(
        &mut db,
        P {
            first: "Josef",
            sur: "Brandt",
            g: Male,
            birth: Some((d(1852, 3, 12), regensburg.clone())),
            death: Some((d(1923, 2, 2), munich.clone())),
            occ: Some("Schlosser"),
        },
    );
    let g2a2 = mk(
        &mut db,
        P {
            first: "Theresia",
            sur: "Brandt",
            g: Female,
            birth: Some((d(1855, 8, 1), regensburg.clone())),
            death: Some((d(1931, 6, 14), regensburg.clone())),
            occ: None,
        },
    );
    let g2a3 = mk(
        &mut db,
        P {
            first: "Anton",
            sur: "Brandt",
            g: Male,
            birth: Some((d(1858, 11, 30), regensburg.clone())),
            death: Some((d(1920, 3, 2), ny.clone())),
            occ: Some("Bäcker"),
        },
    );
    let g2b = mk(
        &mut db,
        P {
            first: "Katharina",
            sur: "Lorenz",
            g: Female,
            birth: Some((d(1857, 5, 20), koeln.clone())),
            death: Some((d(1937, 9, 8), munich.clone())),
            occ: None,
        },
    );
    let g2c = mk(
        &mut db,
        P {
            first: "Wilhelm",
            sur: "Seidel",
            g: Male,
            birth: Some((d(1856, 12, 5), dresden.clone())),
            death: Some((d(1929, 7, 21), munich.clone())),
            occ: Some("Buchdrucker"),
        },
    );
    let g2d = mk(
        &mut db,
        P {
            first: "Luise",
            sur: "Maier",
            g: Female,
            birth: Some((d(1860, 4, 18), stuttgart.clone())),
            death: Some((d(1941, 1, 4), munich.clone())),
            occ: None,
        },
    );

    // generation 3
    let g3a = mk(
        &mut db,
        P {
            first: "Ludwig",
            sur: "Brandt",
            g: Male,
            birth: Some((d(1884, 6, 9), munich.clone())),
            death: Some((d(1958, 10, 12), munich.clone())),
            occ: Some("Ingenieur"),
        },
    );
    let g3a2 = mk(
        &mut db,
        P {
            first: "Franziska",
            sur: "Brandt",
            g: Female,
            birth: Some((d(1887, 2, 25), munich.clone())),
            death: Some((d(1969, 12, 1), passau.clone())),
            occ: Some("Hebamme"),
        },
    );
    let g3b = mk(
        &mut db,
        P {
            first: "Margarethe",
            sur: "Seidel",
            g: Female,
            birth: Some((d(1889, 9, 14), munich.clone())),
            death: Some((d(1972, 3, 30), munich.clone())),
            occ: Some("Schneiderin"),
        },
    );
    let g3c = mk(
        &mut db,
        P {
            first: "Paul",
            sur: "Seidel",
            g: Male,
            birth: Some((d(1892, 1, 22), munich.clone())),
            death: Some((d(1916, 7, 1), munich.clone())),
            occ: None,
        },
    );

    // generation 4
    let g4a = mk(
        &mut db,
        P {
            first: "Heinrich",
            sur: "Brandt",
            g: Male,
            birth: Some((d(1915, 3, 3), munich.clone())),
            death: Some((d(1994, 8, 18), hh.clone())),
            occ: Some("Architekt"),
        },
    );
    let g4b = mk(
        &mut db,
        P {
            first: "Ilse",
            sur: "Hoffmann",
            g: Female,
            birth: Some((d(1919, 11, 11), hh.clone())),
            death: Some((d(2008, 2, 7), hh.clone())),
            occ: Some("Lehrerin"),
        },
    );
    let g4c = mk(
        &mut db,
        P {
            first: "Gertrud",
            sur: "Brandt",
            g: Female,
            birth: Some((d(1918, 7, 27), munich.clone())),
            death: Some((d(2001, 5, 5), munich.clone())),
            occ: None,
        },
    );
    let g4d = mk(
        &mut db,
        P {
            first: "Otto",
            sur: "Brandt",
            g: Male,
            birth: Some((d(1922, 12, 2), munich.clone())),
            death: Some((d(1944, 9, 9), munich.clone())),
            occ: None,
        },
    );

    // generation 5
    let g5a = mk(
        &mut db,
        P {
            first: "Peter",
            sur: "Brandt",
            g: Male,
            birth: Some((d(1948, 5, 16), hh.clone())),
            death: None,
            occ: Some("Arzt"),
        },
    );
    let g5b = mk(
        &mut db,
        P {
            first: "Renate",
            sur: "Vogel",
            g: Female,
            birth: Some((d(1951, 8, 29), koeln.clone())),
            death: None,
            occ: Some("Apothekerin"),
        },
    );
    let g5c = mk(
        &mut db,
        P {
            first: "Ursula",
            sur: "Brandt",
            g: Female,
            birth: Some((d(1952, 1, 3), hh.clone())),
            death: None,
            occ: Some("Journalistin"),
        },
    );

    // generation 6
    let g6a = mk(
        &mut db,
        P {
            first: "Thomas",
            sur: "Brandt",
            g: Male,
            birth: Some((d(1978, 4, 21), hh.clone())),
            death: None,
            occ: Some("Softwareentwickler"),
        },
    );
    let g6b = mk(
        &mut db,
        P {
            first: "Julia",
            sur: "Brandt",
            g: Female,
            birth: Some((d(1981, 10, 7), hh.clone())),
            death: None,
            occ: Some("Biologin"),
        },
    );
    let g6c = mk(
        &mut db,
        P {
            first: "Sarah",
            sur: "Klein",
            g: Female,
            birth: Some((d(1980, 2, 14), stuttgart.clone())),
            death: None,
            occ: None,
        },
    );

    // generation 7
    let g7a = mk(
        &mut db,
        P {
            first: "Lena",
            sur: "Brandt",
            g: Female,
            birth: Some((d(2009, 6, 1), hh.clone())),
            death: None,
            occ: None,
        },
    );
    let g7b = mk(
        &mut db,
        P {
            first: "Jonas",
            sur: "Brandt",
            g: Male,
            birth: Some((d(2012, 9, 19), hh.clone())),
            death: None,
            occ: None,
        },
    );

    let fam = |db: &mut Database,
               f: &Handle,
               m: &Handle,
               kids: &[&Handle],
               marr: Option<(Date, Handle)>|
     -> Handle {
        let fh = db.add_family(Some(f.clone()), Some(m.clone()));
        for k in kids {
            db.add_child(&fh, k);
        }
        if let Some((d, p)) = marr {
            db.add_family_event(&fh, "Marriage", d, Some(p));
        }
        fh
    };
    fam(
        &mut db,
        &g1a,
        &g1b,
        &[&g2a, &g2a2, &g2a3],
        Some((d(1850, 5, 6), regensburg.clone())),
    );
    fam(
        &mut db,
        &g1c,
        &g1d,
        &[&g2b],
        Some((d(1855, 9, 1), koeln.clone())),
    );
    fam(
        &mut db,
        &g1e,
        &g1f,
        &[&g2c],
        Some((a(1854), dresden.clone())),
    );
    fam(
        &mut db,
        &g1g,
        &g1h,
        &[&g2d],
        Some((d(1858, 4, 26), stuttgart.clone())),
    );
    let f2a = fam(
        &mut db,
        &g2a,
        &g2b,
        &[&g3a, &g3a2],
        Some((d(1882, 10, 14), munich.clone())),
    );
    fam(
        &mut db,
        &g2c,
        &g2d,
        &[&g3b, &g3c],
        Some((d(1886, 6, 12), munich.clone())),
    );
    let f3 = fam(
        &mut db,
        &g3a,
        &g3b,
        &[&g4a, &g4c, &g4d],
        Some((d(1912, 5, 18), munich.clone())),
    );
    fam(
        &mut db,
        &g4a,
        &g4b,
        &[&g5a, &g5c],
        Some((d(1946, 8, 3), hh.clone())),
    );
    fam(
        &mut db,
        &g5a,
        &g5b,
        &[&g6a, &g6b],
        Some((d(1976, 7, 10), koeln.clone())),
    );
    fam(
        &mut db,
        &g6a,
        &g6c,
        &[&g7a, &g7b],
        Some((d(2007, 9, 15), hh.clone())),
    );

    // emigration story
    let em = db.add_person_event(&g2a3, "Emigration", d(1883, 4, 2), Some(hh.clone()));
    if let Some(e) = db.events.get_mut(&em) {
        e.description = "Überfahrt nach New York".into();
    }
    // baptism with citation
    let bap = db.add_person_event(&g2a, "Baptism", d(1852, 3, 14), Some(regensburg.clone()));
    let c1 = db.add_citation(&s_kb, "S. 214, Nr. 37");
    if let Some(e) = db.events.get_mut(&bap) {
        e.citations.push(c1);
    }
    let c2 = db.add_citation(&s_sta, "Nr. 1912/488");
    if let Some(f) = db.families.get_mut(&f3) {
        f.citations.push(c2);
    }
    let c3 = db.add_citation(&s_census, "Kapitel 3");
    if let Some(p) = db.people.get_mut(&g4a) {
        p.citations.push(c3);
    }
    let _ = f2a;

    let n1 = db.add_note("Ludwig arbeitete ab 1910 als Ingenieur beim Bau der Isar-Kraftwerke. Er war ein begeisterter Bergsteiger.");
    if let Some(p) = db.people.get_mut(&g3a) {
        p.notes.push(n1);
    }
    let n2 = db
        .add_note("Anton wanderte 1883 nach Amerika aus und eröffnete in Brooklyn eine Bäckerei.");
    if let Some(p) = db.people.get_mut(&g2a3) {
        p.notes.push(n2);
    }
    let m1 = db.add_media(
        "fotos/hochzeit_1912.jpg",
        "Hochzeit Ludwig und Margarethe, 1912",
    );
    if let Some(f) = db.families.get_mut(&f3) {
        f.media.push(m1);
    }
    let m2 = db.add_media("dokumente/auswanderung_anton.pdf", "Passagierliste 1883");
    if let Some(p) = db.people.get_mut(&g2a3) {
        p.media.push(m2);
    }
    db.header.home_person = Some(g6a.clone());
    let _ = (g3c, g4c, g4d, g5c, g6b, g7a, g7b);
    db
}
