//! What each grammar's definitions, uses and locals of a name are told to be.
use super::super::super::navigate::{Kind, Use};
use super::{Found, scan};

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn scanned(path: &str, text: &str, name: &str) -> Result<Found, &'static str> {
    let found = scan(path, text, name, &|| true).ok_or("parsed")?;
    if found.broken {
        return Err("the fixture has syntax errors");
    }
    Ok(found)
}

/// (kind, qualified name, line) of the definitions.
fn defined(found: &Found) -> Vec<(Kind, &str, usize)> {
    found
        .definitions
        .iter()
        .map(|d| (d.kind, d.qualified.as_str(), d.line))
        .collect()
}

/// (kind, line, inside) of the uses that are no local's.
fn used(found: &Found) -> Vec<(Use, usize, &str)> {
    found
        .uses
        .iter()
        .filter(|u| u.local.is_none())
        .map(|u| {
            let inside = u.reference.inside.as_deref().unwrap_or("");
            (u.reference.kind, u.reference.line, inside)
        })
        .collect()
}

const RUST: &str = "\
use crate::wire::read;

/// Reads.
#[inline]
pub fn read(input: &str) -> usize { input.len() }

impl Parser<'_> {
    fn read(&self) -> usize { read(\"read\") } // read
    fn all(&self) -> usize {
        self.read() + wire::read(\"x\") + [\"a\"].iter().map(read).count()
    }
    fn shadow(&self, read: usize) -> usize { read + 1 }
    fn rebound(&self) { let read = read(\"\"); assert_eq!(read, 0); log!(read(1)); }
}
";

#[test]
fn rust_definitions_calls_imports_and_locals_are_told_apart() -> Outcome {
    let found = scanned("src/a.rs", RUST, "read")?;
    assert_eq!(
        defined(&found),
        [
            (Kind::Function, "read", 5),
            (Kind::Function, "Parser::read", 8)
        ]
    );
    // With its doc comment and attribute.
    let first = &found.definitions[0];
    assert_eq!(first.first, 3);
    assert!(first.body.starts_with("/// Reads.\n#[inline]\npub fn read"));
    assert_eq!(
        used(&found),
        [
            (Use::Import, 1, ""),
            (Use::Call, 8, "Parser::read"),
            (Use::Call, 10, "Parser::all"),
            (Use::Call, 10, "Parser::all"),
            (Use::Other, 10, "Parser::all"),
            // The value of `let read = read("")` is still the function.
            (Use::Call, 13, "Parser::rebound"),
        ]
    );
    // The string and the comment.
    assert_eq!(found.in_text, 2);
    // The parameter's use, and the two after the `let`.
    assert_eq!(found.uses.iter().filter(|u| u.local.is_some()).count(), 3);
    let locals: Vec<_> = found.locals.iter().map(|l| l.function.as_str()).collect();
    assert_eq!(locals, ["Parser::shadow", "Parser::rebound"]);
    Ok(())
}

#[test]
fn rust_items_of_every_kind_are_definitions() -> Outcome {
    let text = "\
struct Item { Item: u8 }
enum E { Item, Other }
trait T { fn Item(&self); }
const Item: u8 = 0;
type Item = u8;
mod Item {}
macro_rules! Item { () => {} }
fn f(x: E) -> bool { match x { E::Item => true, Item => false } }
";
    let found = scanned("a.rs", text, "Item")?;
    assert_eq!(
        defined(&found),
        [
            (Kind::Type, "Item", 1),
            (Kind::Field, "Item::Item", 1),
            (Kind::Member, "E::Item", 2),
            (Kind::Declaration, "T::Item", 3),
            (Kind::Constant, "Item", 4),
            (Kind::Alias, "Item", 5),
            (Kind::Module, "Item", 6),
            (Kind::Macro, "Item", 7),
        ]
    );
    assert!(found.locals.is_empty(), "{:?}", found.locals);
    Ok(())
}

#[test]
fn python_definitions_calls_and_locals_are_told_apart() -> Outcome {
    let text = "\
from wire import load

@cached
def load(path):
    \"\"\"load it\"\"\"
    return path

class Store:
    load = None
    def run(self, load=None):
        self.load()
        return load

def main():
    data = load('x')
    load = 3
    return [load for load in data]

LIMIT = load(load=1)
";
    let found = scanned("pkg/a.py", text, "load")?;
    assert_eq!(
        defined(&found),
        [
            (Kind::Function, "load", 4),
            (Kind::Variable, "Store::load", 9)
        ]
    );
    assert_eq!(found.definitions[0].first, 3, "with its decorator");
    assert_eq!(
        used(&found),
        [
            (Use::Import, 1, ""),
            (Use::Call, 11, "Store::run"),
            (Use::Call, 15, "main"),
            (Use::Call, 19, ""),
            (Use::Other, 19, ""),
        ]
    );
    Ok(())
}

#[test]
fn typescript_definitions_calls_and_locals_are_told_apart() -> Outcome {
    let text = "\
import { open } from './wire';
export const open = async (path: string) => path;
export interface Door { open(): void; }
class Gate { #open = 1; open() { return this.#open; } }
function use(gate: Gate, { open }: Door) { gate.open(); return open; }
const table = { open: () => open('x'), other: open };
new open();
// open
";
    let found = scanned("web/a.ts", text, "open")?;
    assert_eq!(
        defined(&found),
        [
            (Kind::Function, "open", 2),
            (Kind::Declaration, "Door::open", 3),
            (Kind::Field, "Gate::#open", 4),
            (Kind::Function, "Gate::open", 4),
            (Kind::Function, "open", 6),
        ]
    );
    assert!(found.definitions[0].body.starts_with("export const open"));
    assert_eq!(
        used(&found),
        [
            (Use::Import, 1, ""),
            (Use::Other, 4, "Gate::open"),
            (Use::Call, 5, "use"),
            (Use::Call, 6, "open"),
            (Use::Other, 6, ""),
            (Use::Call, 7, ""),
        ]
    );
    assert_eq!(found.in_text, 1);
    Ok(())
}

#[test]
fn go_methods_name_their_receiver() -> Outcome {
    let text = "\
package a

type Server struct { Serve int }
type Runner interface { Serve() error }

// Serve runs.
func (s *Server) Serve() error { return nil }

func main() {
\ts := &Server{}
\ts.Serve()
\tfor _, Serve := range list { use(Serve) }
}
";
    let found = scanned("a.go", text, "Serve")?;
    assert_eq!(
        defined(&found),
        [
            (Kind::Field, "Server::Serve", 3),
            (Kind::Declaration, "Runner::Serve", 4),
            (Kind::Function, "Server::Serve", 7),
        ]
    );
    assert_eq!(found.definitions[2].first, 6);
    assert_eq!(used(&found), [(Use::Call, 11, "main")]);
    Ok(())
}

#[test]
fn c_and_cpp_tell_prototypes_from_definitions() -> Outcome {
    let text = "\
#define LIMIT size(3)
int size(int n);
int (*hook)(int);
struct size { int size; };
static int *size(int n) { return size(n); }
int main(void) { int size = 1; struct size *p; return size; }
";
    let found = scanned("a.c", text, "size")?;
    assert_eq!(
        defined(&found),
        [
            (Kind::Declaration, "size", 2),
            (Kind::Type, "size", 4),
            (Kind::Field, "size::size", 4),
            (Kind::Function, "size", 5),
        ]
    );
    assert_eq!(
        used(&found),
        [(Use::Call, 5, "size"), (Use::Other, 6, "main")]
    );
    // The text of a macro isn't parsed.
    assert_eq!(found.in_text, 1);
    let hook = scanned("a.c", text, "hook")?;
    assert_eq!(defined(&hook), [(Kind::Variable, "hook", 3)]);

    let text = "\
namespace io { class File { int read(); }; }
int io::File::read() { return 0; }
template <typename T> T read(T t) { return t; }
int main() { io::File f; return f.read() + io::read<int>(1); }
";
    let found = scanned("a.cpp", text, "read")?;
    assert_eq!(
        defined(&found),
        [
            (Kind::Declaration, "io::File::read", 1),
            (Kind::Function, "io::File::read", 2),
            (Kind::Function, "read", 3),
        ]
    );
    assert_eq!(
        used(&found),
        [(Use::Call, 4, "main"), (Use::Call, 4, "main")]
    );
    Ok(())
}
