//! RustLight uses linear spelling lookup. Parse and print in fragment-local
//! tables and translate spellings at the boundary. Analysis still sees one
//! package table, in first-interned order. Never remap a binding or tuple index.
use super::Symbols;
use crate::transform::*;
use rustlight::util::initial_symtab;

pub(crate) fn parse_fragment(source: &str, package: &mut Symbols) -> Option<Module> {
    let Opt::Some((Symtab::SymTab(names), mut module)) =
        rustlight::parser::parse_module(initial_symtab(), List::from_source(source.as_bytes()))
    else {
        return None;
    };
    let to_global: Vec<_> = vec(names)
        .into_iter()
        .map(|bytes| {
            let bytes = vec(bytes);
            package.intern(std::str::from_utf8(&bytes).expect("UTF-8 symbol"))
        })
        .collect();
    module.remap(&mut |id| to_global[id as usize]);
    Some(module)
}

pub(super) fn print_fragment(mut module: Module, package: &Symbols) -> (Symtab, List<u8>) {
    let mut local = Symbols::new(&initial_symtab());
    module.remap(&mut |id| local.intern(package.name(id)));
    let table = local.table();
    let bytes = rustlight::printer::print_module(table.clone(), module);
    (table, bytes)
}

trait Remap {
    fn remap(&mut self, id: &mut dyn FnMut(u64) -> u64);
}
impl Remap for u64 {
    fn remap(&mut self, id: &mut dyn FnMut(u64) -> u64) {
        *self = id(*self);
    }
}
impl<T: Remap> Remap for Box<T> {
    fn remap(&mut self, id: &mut dyn FnMut(u64) -> u64) {
        self.as_mut().remap(id);
    }
}
impl<T: Remap> Remap for Opt<T> {
    fn remap(&mut self, id: &mut dyn FnMut(u64) -> u64) {
        if let Opt::Some(t) = self {
            t.remap(id);
        }
    }
}
impl<T: Clone + Remap> Remap for List<T> {
    fn remap(&mut self, id: &mut dyn FnMut(u64) -> u64) {
        each(self, |t| t.remap(id));
    }
}
impl<A: Remap, B: Remap> Remap for (A, B) {
    fn remap(&mut self, id: &mut dyn FnMut(u64) -> u64) {
        self.0.remap(id);
        self.1.remap(id);
    }
}

// Explicitly enumerate the fields carrying symbols. A change to a generated
// constructor must fail compilation until its spelling fields are classified.
macro_rules! symbols {
    ($ty:ident { $($pat:pat => [$($v:ident),*]),+ $(,)? }) => {
        impl Remap for $ty {
            fn remap(&mut self, id:&mut dyn FnMut(u64)->u64){
                use rustlight::ast::$ty::*;
                match self { $($pat => { $($v.remap(id);)* }),+ }
            }
        }
    };
}
impl Remap for Vis {
    fn remap(&mut self, _: &mut dyn FnMut(u64) -> u64) {}
}
symbols!(Module {Module(path,items)=>[path,items]});
symbols!(Ident {Raw(n)|Local(n,_)=>[n],Global(n,path)=>[n,path],Gen(_)=>[]});
symbols!(Lt {LtStatic|LtAnon=>[],LtNamed(n)=>[n]});
symbols!(Member {NamedField(n)=>[n],TupleIdx(_)=>[]});
symbols!(PathRef {PathRef(written,resolved)=>[written,resolved]});
symbols!(Bound {BTrait(path,ts)=>[path,ts],BLifetime(l)=>[l]});
symbols!(Gparam {GPType(n,bs)=>[n,bs],GPLifetime(l)=>[l]});
symbols!(Wpred {WType(t,bs)=>[t,bs],WLifetime(l,ls)=>[l,ls]});
symbols!(FnDecl {FnDecl(_,_,sig,body)=>[sig,body]});
symbols!(FnSig {FnSig(n,gs,args,ret,ws)=>[n,gs,args,ret,ws]});
symbols!(Fields {FUnit=>[],FTuple(fs)=>[fs],FNamed(fs)=>[fs]});
symbols!(UseTree {UName(n)=>[n],URename(a,b)=>[a,b],UGlob=>[],UPath(n,u)=>[n,u],UGroup(us)=>[us]});
// Macro names and token trees store spelling bytes, never symbol IDs.
symbols!(Item {
    IMacro(_)=>[],
    IFn(f)=>[f], IStruct(_,_,n,gs,ws,fs)=>[n,gs,ws,fs], IEnum(_,_,n,gs,ws,vs)=>[n,gs,ws,vs],
    ITrait(_,_,p,gs,bs,ws,fs)=>[p,gs,bs,ws,fs], IImpl(_,gs,p,t,ws,fs)=>[gs,p,t,ws,fs],
    IAlias(_,n,gs,ws,t)=>[n,gs,ws,t], IConst(_,n,t,e)=>[n,t,e], IUse(_,u)=>[u],
    IMod(_,n,body)=>[n,body], IAttributed(_,item)=>[item], IModuleLints(_,items)=>[items]
});
symbols!(Ty {
    TyUnit|TyBool|TyInt(_)|TyBigInt|TyStr|TyNever|TySelf|TyInfer=>[],
    TyTuple(ts)=>[ts],TyRef(l,_,t)=>[l,t],TyBox(t)|TyRc(t)|TySlice(t)|TyPhantom(t)|TyArray(t,_)=>[t],
    TyDynFn(ts,r)=>[ts,r],TyAdt(p,ts)=>[p,ts],TyVar(n)=>[n],TyContainer(p,_,t)=>[p,t]
});
symbols!(Pat {
    PWild|PLit(_)|PRange(_,_,_)=>[], PRawIdent(n)=>[n], PVar(_,i)=>[i],PAt(_,i,p)=>[i,p],
    PRef(_,p)=>[p],PTuple(ps)|POr(ps)=>[ps],PCtor(path,ps)=>[path,ps],
    PAssocUnit(p,ts,n)=>[p,ts,n],PStruct(p,fs,_)=>[p,fs]
});
symbols!(Blk {Body(ss,tail)=>[ss,tail]});
symbols!(Stmt {
    SLet(p,t,e)=>[p,t,e],SExpr(e,_)=>[e],SReturn(e)=>[e],
    SBreak|SContinue|SMacro(_)=>[],SLocalFn(f)=>[f]
});
symbols!(Arm {Arm(p,g,e)=>[p,g,e]});
symbols!(Expr {Expr(k,t)=>[k,t]});
symbols!(Ekind {
    ELit(_)|EPanic(_)=>[],EVar(i)=>[i],EPath(p,ts)=>[p,ts],EAssocPath(p,ts,n)=>[p,ts,n],
    ETuple(es)|EArray(es)=>[es],ECtor(p,ts,es)=>[p,ts,es],EStruct(p,ts,fs)=>[p,ts,fs],
    EField(e,m)=>[e,m],EIndex(a,b)|EBinOp(_,a,b)|EAssign(a,b)|EAssignOp(_,a,b)=>[a,b],
    EUnOp(_,e)|EBorrow(_,e)=>[e],ECast(e,t)=>[e,t],ECall(f,ts,es)=>[f,ts,es],
    EMethod(e,n,ts,es,p)=>[e,n,ts,es,p],ETraitCall(p,t,n,ts,es)=>[p,t,n,ts,es],
    EIdentity(p,ts,e)=>[p,ts,e], EBoxNew(p,e)|ERcNew(p,e)=>[p,e],
    EClosure(_,args,t,e)=>[args,t,e],EBlock(b)|ELoop(b)=>[b],EIf(x,b,y)=>[x,b,y],
    EIfLet(p,x,b,y)=>[p,x,b,y],EIfLetChain(cs,b,y)=>[cs,b,y],
    EMatch(e,arms)=>[e,arms],EWhile(e,b)=>[e,b]
});
