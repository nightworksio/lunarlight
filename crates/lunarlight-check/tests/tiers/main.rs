//! Each tier of the command over the fixture project, with fakes of the
//! heavy tools and the kit's own scripts: what each finds, and the code
//! the run ends with.

#[cfg(test)]
mod cassettes;
#[cfg(test)]
mod coverage;
#[cfg(test)]
mod fuzz;
#[cfg(test)]
mod install;
#[cfg(test)]
mod language;
#[cfg(test)]
mod messages;
#[cfg(test)]
mod mutants;
#[cfg(test)]
mod project;
#[cfg(test)]
mod secrets;
#[cfg(test)]
mod suite;
#[cfg(test)]
mod supply_chain;
#[cfg(test)]
mod vectors;
