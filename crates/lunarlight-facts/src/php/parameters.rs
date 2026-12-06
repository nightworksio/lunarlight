//! The parameters of the functions of PHP, and the names that are them.

use php_ast::Param;

use super::Reader;
use crate::Parameter;
use crate::scope::Sees;

impl Reader<'_> {
    /// Keeps what the function at `place` takes, and reads it with `read`,
    /// where a name that is one of its `parameters` is that parameter. What
    /// else of the names around it the function sees, `sees` says.
    pub(super) fn takes(
        &mut self,
        place: usize,
        parameters: &[Param<'_, '_>],
        sees: Sees,
        read: impl FnOnce(&mut Self),
    ) {
        self.scopes.function(Some(place), sees);
        for (index, parameter) in parameters.iter().enumerate() {
            if let Some(name) = parameter.name.as_str() {
                self.scopes.declare(name, Some(index));
            }
        }
        let parameter = |parameter: &Param<'_, '_>| Parameter {
            name: parameter.name.as_str().map(str::to_owned),
            default: parameter.default.as_ref().map(|value| self.value(value)),
            reference: parameter.by_ref,
            variadic: parameter.variadic,
            at: self.at(parameter.span),
        };
        let kept = parameters.iter().map(parameter).collect();
        if let Some(declaration) = self.facts.declarations.get_mut(place) {
            declaration.parameters = kept;
        }
        self.inside(place, read);
        self.scopes.leave();
    }
}

#[cfg(test)]
mod tests;
