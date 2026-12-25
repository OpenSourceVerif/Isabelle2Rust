use crate::transform::*;
#[derive(Default)]
pub struct Symbols {
    pub names: Vec<String>,
    ids: BTreeMap<String, u64>,
    table: std::cell::OnceCell<Symtab>,
}
impl Symbols {
    pub fn new(tab: &Symtab) -> Self {
        let Symtab::SymTab(xs) = tab;
        let names: Vec<String> = vec(xs.clone())
            .into_iter()
            .map(|s| String::from_utf8(vec(s)).expect("UTF-8 symbol"))
            .collect();
        Self {
            table: std::cell::OnceCell::from(tab.clone()),
            ids: names
                .iter()
                .enumerate()
                .rev()
                .map(|(i, n)| (n.clone(), i as u64))
                .collect(),
            names,
        }
    }
    pub fn name(&self, id: u64) -> &str {
        &self.names[id as usize]
    }
    pub fn id(&self, s: &str) -> Option<u64> {
        self.ids.get(s).copied()
    }
    pub fn intern(&mut self, s: &str) -> u64 {
        if let Some(i) = self.id(s) {
            return i;
        }
        self.ids.insert(s.to_owned(), self.names.len() as u64);
        self.table.take();
        self.names.push(s.to_owned());
        (self.names.len() - 1) as u64
    }
    pub fn table(&self) -> Symtab {
        self.table
            .get_or_init(|| {
                Symtab::SymTab(list(
                    self.names
                        .iter()
                        .map(|s| List::from_source(s.as_bytes()))
                        .collect(),
                ))
            })
            .clone()
    }
}
