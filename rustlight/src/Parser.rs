use ::std::convert::identity;
use crate::Arith::suc;
use crate::Bytes::List;
use crate::Lexer::Lexeme;
use crate::Lexer::intern_tokens;
use crate::Lexer::lex_text;
use crate::Lexer::source_chars;
use crate::Option::bind;
use crate::Option::map_option;
use crate::Parse_Items::read_item;
use crate::Parse_Items::read_module_items;
use crate::Parse_Types::ty_fuel;
use crate::RL_Ident::Symtab;
use crate::RL_Ident::initial_symtab;
use crate::RL_Ident::intern;
use crate::RL_Syntax::Crate;
use crate::RL_Syntax::Item;
use crate::RL_Syntax::Module;
use crate::RustLight::Option;

use std::rc::Rc;

pub fn parse_text (tab: Symtab, source: List<u8>) -> Option<(Symtab, Module)> {
    bind(
        lex_text(source.clone()),
        (({
            let tab_cap = tab.clone();
            Rc::new(move |tokens: List<Lexeme>| -> Option<(Symtab, Module)> {
                bind(
                    intern_tokens(tab_cap.clone(), tokens.clone()),
                    (({
                        let tokens_cap = tokens.clone();
                        Rc::new(move |taba: Symtab| -> Option<(Symtab, Module)> {
                            {
                                let fuel = suc(ty_fuel(tokens_cap.clone()));
                                bind(
                                    read_module_items(fuel.clone(), (({
                                        let tab_capa = taba.clone();
let fuel_cap = fuel.clone();
Rc::new(move |a: List<Lexeme>| -> Option<(Item, List<Lexeme>)> {
    read_item(fuel_cap.clone(), tab_capa.clone(), a.clone())
})
                                    }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Item, List<Lexeme>)>>), tokens_cap.clone()),
                                    (({
                                        let tab_capa = taba.clone();
Rc::new(move |items: List<Item>| -> Option<(Symtab, Module)> {
    Option::Some ((tab_capa.clone(), Module::Module (identity::<List<u64>>(List::nil()), items.clone())))
})
                                    }) as Rc<dyn Fn(List<Item>) -> Option<(Symtab, Module)>>)
                                )
                            }
                        })
                    }) as Rc<dyn Fn(Symtab) -> Option<(Symtab, Module)>>)
                )
            })
        }) as Rc<dyn Fn(List<Lexeme>) -> Option<(Symtab, Module)>>)
    )
}

pub fn intern_path
    (x1ba: Symtab, xa: List<List<u8>>) -> Option<(Symtab, List<u64>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<(List<u8>, List<List<u8>>)>::None => Option::Some ((x1ba.clone(), identity::<List<u64>>(List::nil()))),
        Option::Some ((y, ys)) => bind(
            intern(x1ba.clone(), y.clone()),
            (({
                let ys_cap = ys.clone();
                Rc::new(move |a: (Symtab, u64)| -> Option<(Symtab, List<u64>)> {
                    match a.clone() {
                        (next, i) => bind(
                            intern_path(next.clone(), ys_cap.clone()),
                            (({
                                let i_cap = i.clone();
                                Rc::new(move |aa: (Symtab, List<u64>)| -> Option<(Symtab, List<u64>)> {
                                    match aa.clone() {
                                        (finala, path) => Option::Some ((finala.clone(), identity::<List<u64>>(List::cons(i_cap.clone(),
                                 path.clone())))),
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((Symtab, List<u64>)) -> Option<(Symtab, List<u64>)>>)
                        ),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((Symtab, u64)) -> Option<(Symtab, List<u64>)>>)
        ),
        _ => panic!("non-exhaustive match")
    }
}

pub fn parse_module
    (tab: Symtab, source: List<u8>) -> Option<(Symtab, Module)> {
    parse_text(tab.clone(), source_chars(source.clone()))
}

pub fn parse_modules
    (x1ba: Symtab,
      xa: List<(List<List<u8>>, List<u8>)>) -> Option<(Symtab, List<Module>)> {
    match crate::Bytes::uncons(xa.clone()) {
        Option::<((List<List<u8>>, List<u8>), List<(List<List<u8>>, List<u8>)>)>::None => Option::Some ((x1ba.clone(), identity::<List<Module>>(List::nil()))),
        Option::Some (((x4a, x3a), ys)) => bind(
            intern_path(x1ba.clone(), x4a.clone()),
            (({
                let ys_cap = ys.clone();
                let x3a_cap = x3a.clone();
                Rc::new(move |a: (Symtab, List<u64>)| -> Option<(Symtab, List<Module>)> {
                    match a.clone() {
                        (tab, path) => bind(
                            parse_module(tab.clone(), x3a_cap.clone()),
                            (({
                                let path_cap = path.clone();
                                let ys_capa = ys_cap.clone();
                                Rc::new(move |aa: (Symtab, Module)| -> Option<(Symtab, List<Module>)> {
                                    match aa.clone() {
                                        (names, parsed_module) => bind(
    parse_modules(names.clone(), ys_capa.clone()),
    (({
        let path_capa = path_cap.clone();
        let parsed_module_cap = parsed_module.clone();
        Rc::new(move |ab: (Symtab, List<Module>)| -> Option<(Symtab, List<Module>)> {
            match ab.clone() {
                (finala, modules) => Option::Some ((finala.clone(), identity::<List<Module>>(List::cons(({
                    let Module::Module (_, ac) = parsed_module_cap.clone();
                    Module::Module (path_capa.clone(), ac.clone())
                }), modules.clone())))),
                _ => panic!("non-exhaustive match")
            }
        })
    }) as Rc<dyn Fn((Symtab, List<Module>)) -> Option<(Symtab, List<Module>)>>)
),
_ => panic!("non-exhaustive match")
                                    }
                                })
                            }) as Rc<dyn Fn((Symtab, Module)) -> Option<(Symtab, List<Module>)>>)
                        ),
                        _ => panic!("non-exhaustive match")
                    }
                })
            }) as Rc<dyn Fn((Symtab, List<u64>)) -> Option<(Symtab, List<Module>)>>)
        ),
        _ => panic!("non-exhaustive match")
    }
}

pub fn parse_crate
    (sources: List<(List<List<u8>>, List<u8>)>) -> Option<Crate> {
    map_option(
        ((Rc::new(move |a: (Symtab, List<Module>)| -> Crate {
            match a.clone() {
                (aa, b) => Crate::Crate (aa.clone(), b.clone()),
                _ => panic!("non-exhaustive match")
            }
        })) as Rc<dyn Fn((Symtab, List<Module>)) -> Crate>),
        parse_modules(initial_symtab(), sources.clone())
    )
}
