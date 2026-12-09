//! Editing operations shared by all front ends.

use crate::model::{Database, Gender, Handle};

impl Database {
    /// Add a new relative of `of`: kind = "father" | "mother" | "partner" | "child" | "sibling".
    /// Returns the new person, or `None` if `of` does not exist.
    pub fn add_relative(&mut self, of: &Handle, kind: &str) -> Option<Handle> {
        let p = self.people.get(of).cloned()?;
        let sur = p.name.surname();
        let new = match kind {
            "father" | "mother" => {
                let father = kind == "father";
                let n = if father {
                    self.add_person("", &sur, Gender::Male)
                } else {
                    self.add_person("", "", Gender::Female)
                };
                let fam = match self.main_parent_family(of) {
                    Some(f) => f,
                    None => {
                        let f = self.add_family(None, None);
                        self.add_child(&f, of);
                        f
                    }
                };
                let taken = self
                    .families
                    .get(&fam)
                    .map(|f| if father { f.father.is_some() } else { f.mother.is_some() })
                    .unwrap_or(false);
                if taken {
                    // already has a father / mother: separate family
                    let f2 = if father {
                        self.add_family(Some(n.clone()), None)
                    } else {
                        self.add_family(None, Some(n.clone()))
                    };
                    self.add_child(&f2, of);
                } else {
                    let f = self.families.get_mut(&fam).unwrap();
                    if father {
                        f.father = Some(n.clone());
                    } else {
                        f.mother = Some(n.clone());
                    }
                    self.people.get_mut(&n).unwrap().parent_in.push(fam);
                }
                n
            }
            "partner" => {
                let g = match p.gender {
                    Gender::Male => Gender::Female,
                    Gender::Female => Gender::Male,
                    Gender::Unknown => Gender::Unknown,
                };
                let n = self.add_person("", "", g);
                // fill an existing family without partner first
                let free = p
                    .parent_in
                    .iter()
                    .find(|f| self.families.get(*f).map(|fam| self.spouse_in(fam, of).is_none()).unwrap_or(false))
                    .cloned();
                if let Some(f) = free {
                    let fam = self.families.get_mut(&f).unwrap();
                    if fam.father.is_none() && fam.mother.as_ref() == Some(of) {
                        fam.father = Some(n.clone());
                    } else {
                        fam.mother = Some(n.clone());
                    }
                    self.people.get_mut(&n).unwrap().parent_in.push(f);
                } else if p.gender == Gender::Female {
                    self.add_family(Some(n.clone()), Some(of.clone()));
                } else {
                    self.add_family(Some(of.clone()), Some(n.clone()));
                }
                n
            }
            "child" => {
                let child_sur = if p.gender == Gender::Male || p.gender == Gender::Unknown {
                    sur.clone()
                } else {
                    p.parent_in
                        .first()
                        .and_then(|f| self.families.get(f))
                        .and_then(|f| f.father.clone())
                        .and_then(|h| self.people.get(&h))
                        .map(|f| f.name.surname())
                        .unwrap_or(sur.clone())
                };
                let n = self.add_person("", &child_sur, Gender::Unknown);
                let fam = match p.parent_in.first() {
                    Some(f) => f.clone(),
                    None => {
                        if p.gender == Gender::Female {
                            self.add_family(None, Some(of.clone()))
                        } else {
                            self.add_family(Some(of.clone()), None)
                        }
                    }
                };
                self.add_child(&fam, &n);
                n
            }
            _ => {
                // sibling
                let n = self.add_person("", &sur, Gender::Unknown);
                let fam = match self.main_parent_family(of) {
                    Some(f) => f,
                    None => {
                        let f = self.add_family(None, None);
                        self.add_child(&f, of);
                        f
                    }
                };
                self.add_child(&fam, &n);
                n
            }
        };
        Some(new)
    }
}
