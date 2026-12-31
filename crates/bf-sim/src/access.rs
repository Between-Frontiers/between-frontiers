//! Access by type: a rule of the month or of the week gets only the parts of the world it names,
//! and what it promises the scheduler comes from the same names.
//!
//! A [`System`] gets the whole [`GameWorld`] and says apart, in `access`, what it reads and writes.
//! Nobody checks one against the other: a system that reads more than it says may be run beside the
//! one that writes it, and compute from a state no order explains. A [`Rule`] cannot: its `compute`
//! gets a view with the parts it reads, its `apply` one with the parts it writes, a part left out
//! does not compile, and [`Typed`] gives the scheduler the access of the two views.

use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};

use crate::game::GameWorld;

/// The parts of the world a rule may name: each field of [`GameWorld`], its type and the resource
/// the scheduler orders it by. Several fields share a resource, so the name is what a rule asks
/// for. A field comes in with the first rule that names it.
macro_rules! parts {
    ($( $field:ident: $ty:ty = $resource:expr; )*) => {
        /// The type and the resource of each part.
        pub mod part {
            $(
                pub mod $field {
                    pub type Type = $ty;
                    pub const RESOURCE: laplace_schelling::schedule::ResourceId = $resource;
                    // The type is that of the field.
                    const _: fn(&crate::game::GameWorld) -> &Type = |w| &w.$field;
                }
            )*
        }
    };
}

parts! {
    demography: crate::demography::DemographyState = crate::demography::DEMOGRAPHY;
    econ: crate::econ::Economy = crate::econ::week::ECON;
    war: crate::war::WarState = crate::war::state::WAR;
    war_memory: crate::war::memory::WarMemory = crate::war::state::WAR;
}

/// A view of some parts of the world, all read.
pub trait ReadView<'a> {
    fn access(access: Access) -> Access;
    fn of(world: &'a GameWorld) -> Self;
}

/// A view of some parts of the world, each read or written.
pub trait WriteView<'a> {
    fn access(access: Access) -> Access;
    fn of(world: &'a mut GameWorld) -> Self;
}

/// `view!(struct Name reads { a, b })` is a [`ReadView`] with the fields `a` and `b` of the world;
/// `view!(struct Name writes { a } reads { b })` a [`WriteView`] that changes `a` and reads `b`.
macro_rules! view {
    ($(#[$doc:meta])* $vis:vis struct $name:ident reads { $($r:ident),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy)]
        $vis struct $name<'a> {
            $( pub $r: &'a $crate::access::part::$r::Type, )+
        }

        impl<'a> $crate::access::ReadView<'a> for $name<'a> {
            fn access(
                access: laplace_schelling::schedule::Access,
            ) -> laplace_schelling::schedule::Access {
                access $( .read($crate::access::part::$r::RESOURCE) )+
            }

            fn of(world: &'a $crate::game::GameWorld) -> Self {
                Self { $( $r: &world.$r, )+ }
            }
        }
    };
    ($(#[$doc:meta])* $vis:vis struct $name:ident
        writes { $($w:ident),+ $(,)? } reads { $($r:ident),* $(,)? }) => {
        $(#[$doc])*
        $vis struct $name<'a> {
            $( pub $w: &'a mut $crate::access::part::$w::Type, )+
            $( pub $r: &'a $crate::access::part::$r::Type, )*
        }

        impl<'a> $crate::access::WriteView<'a> for $name<'a> {
            fn access(
                access: laplace_schelling::schedule::Access,
            ) -> laplace_schelling::schedule::Access {
                access
                    $( .write($crate::access::part::$w::RESOURCE) )+
                    $( .read($crate::access::part::$r::RESOURCE) )*
            }

            fn of(world: &'a mut $crate::game::GameWorld) -> Self {
                Self { $( $w: &mut world.$w, )+ $( $r: &world.$r, )* }
            }
        }
    };
}
pub(crate) use view;

/// A system that gets only the parts of the world it names. As with a [`System`], `compute` runs
/// beside others and changes nothing; `apply` runs alone, in the order of the schedule.
pub trait Rule: Send + Sync + 'static {
    type Reads<'a>: ReadView<'a>;
    type Writes<'a>: WriteView<'a>;
    type Changes: Send + 'static;

    /// Seeds the rule's random numbers: renaming a rule changes the world.
    fn name(&self) -> &'static str;
    fn cadence(&self) -> Cadence;
    fn compute(&self, ctx: &TickCtx, world: Self::Reads<'_>) -> Self::Changes;
    fn apply(&self, ctx: &TickCtx, changes: Self::Changes, world: Self::Writes<'_>);
}

/// A [`Rule`] as the scheduler takes it.
pub struct Typed<R>(pub R);

impl<R: Rule> System<GameWorld> for Typed<R> {
    type Changes = R::Changes;

    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn cadence(&self) -> Cadence {
        self.0.cadence()
    }

    fn access(&self) -> Access {
        let reads = <R::Reads<'static> as ReadView<'static>>::access(Access::new());
        <R::Writes<'static> as WriteView<'static>>::access(reads)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Self::Changes {
        self.0.compute(ctx, R::Reads::of(world))
    }

    fn apply(&self, ctx: &TickCtx, changes: Self::Changes, world: &mut GameWorld) {
        self.0.apply(ctx, changes, R::Writes::of(world));
    }
}
