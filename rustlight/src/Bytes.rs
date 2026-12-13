// @isabelle2rust:raw_code_module

use std::ops::Range;
use std::rc::Rc;

#[derive(Clone)]
enum Buffer {
    Source(Rc<[u8]>),
    Literal(&'static [u8]),
}

impl Buffer {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Source(buf) => buf,
            Self::Literal(buf) => buf,
        }
    }
}

// A view carries the backing storage across generated 'static closures.
// The conversion is the identity for the only view constructor, List<u8>.
enum Repr<T> {
    Nil,
    Cons(Rc<(T, List<T>)>),
    View(Buffer, Range<usize>, fn(u8) -> T),
}

pub struct List<T>(Repr<T>);

impl<T> Clone for List<T> {
    fn clone(&self) -> Self {
        Self(match &self.0 {
            Repr::Nil => Repr::Nil,
            Repr::Cons(node) => Repr::Cons(node.clone()),
            Repr::View(buf, range, convert) => Repr::View(buf.clone(), range.clone(), *convert),
        })
    }
}

impl<T> From<&List<T>> for List<T> {
    fn from(list: &List<T>) -> Self { list.clone() }
}

impl<T> List<T> {
    pub fn nil() -> Self { Self(Repr::Nil) }
    pub fn cons(value: T, tail: Self) -> Self { Self(Repr::Cons(Rc::new((value, tail)))) }
}

impl<T: Clone> List<T> {
    pub fn pop(&mut self) -> Option<T> {
        match &mut self.0 {
            Repr::Nil => None,
            Repr::View(buf, range, convert) => range.next().map(|i| convert(buf.bytes()[i])),
            Repr::Cons(_) => {
                let Repr::Cons(node) = std::mem::replace(&mut self.0, Repr::Nil) else { unreachable!() };
                let (value, tail) = Rc::unwrap_or_clone(node);
                *self = tail;
                Some(value)
            }
        }
    }
}

impl<T> Drop for List<T> {
    fn drop(&mut self) {
        while let Repr::Cons(node) = std::mem::replace(&mut self.0, Repr::Nil) {
            match Rc::try_unwrap(node) {
                Ok((_, mut tail)) => self.0 = std::mem::replace(&mut tail.0, Repr::Nil),
                Err(_) => break,
            }
        }
    }
}

impl List<u8> {
    fn view(buffer: Buffer) -> Self {
        let end = buffer.bytes().len();
        Self(Repr::View(buffer, 0..end, std::convert::identity))
    }

    pub fn from_source(source: &[u8]) -> Self { Self::view(Buffer::Source(Rc::from(source))) }

    pub fn literal(bytes: &'static [u8]) -> Self { Self::view(Buffer::Literal(bytes)) }

    pub fn as_slice(&self) -> Option<&[u8]> {
        match &self.0 {
            Repr::View(buf, range, _) => Some(&buf.bytes()[range.clone()]),
            Repr::Nil => Some(&[]),
            Repr::Cons(_) => None,
        }
    }

    fn split_at(&self, offset: usize) -> (Self, Self) {
        let Repr::View(buf, range, convert) = &self.0 else { unreachable!() };
        let mid = range.start + offset;
        (Self(Repr::View(buf.clone(), range.start..mid, *convert)),
         Self(Repr::View(buf.clone(), mid..range.end, *convert)))
    }
}

pub fn contiguous(mut input: List<u8>) -> List<u8> {
    if input.as_slice().is_some() { return input; }
    let mut bytes = Vec::new();
    while let Some(byte) = input.pop() { bytes.push(byte); }
    List::view(Buffer::Source(bytes.into()))
}

pub fn text_split(n: num_bigint::BigInt, mut input: List<u8>) -> (List<u8>, List<u8>) {
    let count = usize::try_from(n).unwrap_or(usize::MAX);
    if let Repr::View(_, range, _) = &input.0 {
        return input.split_at(count.min(range.len()));
    }
    let mut prefix = Vec::new();
    for _ in 0..count {
        let Some(b) = input.pop() else { break };
        prefix.push(b);
    }
    (prefix.into_iter().rev().fold(List::nil(), |xs, b| List::cons(b, xs)), input)
}

pub fn text_length(mut text: List<u8>) -> num_bigint::BigInt {
    let mut n = 0usize;
    loop {
        if let Some(bytes) = text.as_slice() { return (n + bytes.len()).into(); }
        text.pop();
        n += 1;
    }
}

pub fn text_equal(mut a: List<u8>, mut b: List<u8>) -> bool {
    loop {
        if let (Some(x), Some(y)) = (a.as_slice(), b.as_slice()) { return x == y; }
        match (a.pop(), b.pop()) {
            (None, None) => return true,
            (Some(x), Some(y)) if x == y => continue,
            _ => return false,
        }
    }
}

pub fn byte_span(predicate: Rc<dyn Fn(u8) -> bool>, mut input: List<u8>) -> (List<u8>, List<u8>) {
    if let Repr::View(buf, range, _) = &input.0 {
        let count = buf.bytes()[range.clone()].iter().take_while(|&&b| predicate(b)).count();
        return input.split_at(count);
    }
    let mut prefix = Vec::new();
    while let Some(head) = input.pop() {
        if !predicate(head) {
            input = List::cons(head, input);
            break;
        }
        prefix.push(head);
    }
    (prefix.into_iter().rev().fold(List::nil(), |xs, b| List::cons(b, xs)), input)
}

// Reuse an input prefix only after checking its bytes. This also supports
// computed spellings and callers supplying an ordinary linked HOL list.
pub fn spelling_view(source: List<u8>, spelling: List<u8>) -> List<u8> {
    if let Repr::View(buf, range, _) = &source.0 {
        let bytes = &buf.bytes()[range.clone()];
        let length = if let Some(s) = spelling.as_slice() {
            if !bytes.starts_with(s) { return spelling; }
            s.len()
        } else {
            let mut chars = spelling.clone();
            let mut n = 0;
            while let Some(b) = chars.pop() {
                if bytes.get(n) != Some(&b) { return spelling; }
                n += 1;
            }
            n
        };
        return source.split_at(length).0;
    }
    spelling
}

pub fn uncons<T: Clone>(mut xs: List<T>) -> crate::RustLight::Option<(T, List<T>)> {
    match xs.pop() {
        None => crate::RustLight::Option::None,
        Some(value) => crate::RustLight::Option::Some((value, xs)),
    }
}

