//! What a file hands to the scripts of other files: the functions it shares,
//! and the private ones those call.

use decay_ir::{Instruction, IrFunction};

/// The functions in `declared`, and every other function of the file they
/// call, directly or through one another.
///
/// Those others stay the file's own. Each comes along under a name no script
/// can write, with the calls to it changed to match, so a function the caller
/// keeps under the same name is neither replaced nor called in its place.
pub(super) fn shared_with_helpers(
    file: &str,
    functions: &[IrFunction],
    declared: &[String],
) -> Vec<IrFunction> {
    let mut taken: Vec<usize> = (0..functions.len())
        .filter(|index| declared.contains(&functions[*index].name))
        .collect();
    let mut linked = Vec::new();
    let mut next = 0;
    while let Some(&index) = taken.get(next) {
        next += 1;
        let mut function = functions[index].clone();
        if !declared.contains(&function.name) {
            function.name = private_name(file, &function.name);
        }
        for instruction in &mut function.instructions {
            let Instruction::Call { callee, .. } = instruction else {
                continue;
            };
            let [name] = callee.0.as_mut_slice() else {
                continue;
            };
            if declared.contains(name) {
                continue;
            }
            let Some(helper) = functions.iter().position(|known| known.name == *name) else {
                continue;
            };
            if !taken.contains(&helper) {
                taken.push(helper);
            }
            *name = private_name(file, name);
        }
        linked.push(function);
    }
    linked
}

/// What a file's private function is called in a program of another file. The
/// space makes it a name no script can declare.
fn private_name(file: &str, name: &str) -> String {
    format!("{name} of {file}")
}
