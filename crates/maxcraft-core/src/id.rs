//! Typed nonzero identities and monotonically increasing allocation.
//! Identity scopes belong to their owning document/registry; an ID is not a
//! globally unique identifier and does not guarantee that an entity exists.

use crate::{CoreError, CoreResult};
use std::{marker::PhantomData, num::NonZeroU64};

/// The tag prevents accidentally passing a layer ID where a node ID is needed.
///
/// ```compile_fail
/// use maxcraft_core::{LayerId, NodeId};
/// let node = NodeId::from_raw(1).unwrap();
/// let _layer: LayerId = node;
/// ```
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Id<Tag> {
    raw: NonZeroU64,
    tag: PhantomData<fn() -> Tag>,
}

impl<Tag> Id<Tag> {
    /// Decode an identity from storage. Zero is reserved and never valid.
    pub const fn from_raw(raw: u64) -> Option<Self> {
        match NonZeroU64::new(raw) {
            Some(raw) => Some(Self {
                raw,
                tag: PhantomData,
            }),
            None => None,
        }
    }

    /// The stable integer representation for future document serialization.
    pub const fn get(self) -> u64 {
        self.raw.get()
    }
}

// Marker types make domains distinct at compile time, with no runtime fields.
macro_rules! identity {
    ($tag:ident, $name:ident) => {
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub enum $tag {}
        pub type $name = Id<$tag>;
    };
}

identity!(SceneTag, SceneId);
identity!(NodeTag, NodeId);
identity!(LayerTag, LayerId);
identity!(MeshTag, MeshId);
identity!(MaterialTag, MaterialId);

/// Own one allocator per identity domain and scope. IDs are never recycled
/// during that allocator's lifetime, even after an entity is deleted.
/// Deliberately not Clone or Copy: duplicating a live allocator can duplicate IDs.
#[derive(Debug)]
pub struct IdAllocator<Tag> {
    next: Option<NonZeroU64>,
    tag: PhantomData<fn() -> Tag>,
}

impl<Tag> Default for IdAllocator<Tag> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Tag> IdAllocator<Tag> {
    pub const fn new() -> Self {
        Self {
            next: Some(NonZeroU64::MIN),
            tag: PhantomData,
        }
    }

    /// The next raw value, or None once the numeric space is exhausted.
    pub fn next_raw(&self) -> Option<u64> {
        self.next.map(NonZeroU64::get)
    }

    /// Return the next ID without wrapping to zero on overflow.
    pub fn allocate(&mut self) -> CoreResult<Id<Tag>> {
        let raw = self.next.ok_or(CoreError::IdExhausted)?;
        self.next = raw.get().checked_add(1).and_then(NonZeroU64::new);
        Ok(Id {
            raw,
            tag: PhantomData,
        })
    }

    /// Advance beyond an imported ID without moving backward. Importers must
    /// independently reject duplicate entities and validate ownership.
    pub fn reserve_through(&mut self, id: Id<Tag>) {
        let raw = id.get();
        if self.next.is_some_and(|next| next.get() <= raw) {
            self.next = raw.checked_add(1).and_then(NonZeroU64::new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_is_invalid_and_raw_round_trips() {
        assert_eq!(NodeId::from_raw(0), None);
        for raw in [1, 42, u64::MAX] {
            assert_eq!(NodeId::from_raw(raw).unwrap().get(), raw);
        }
    }

    #[test]
    fn allocates_in_order_without_reusing_ids() {
        let mut ids = IdAllocator::<NodeTag>::new();
        assert_eq!(ids.allocate().unwrap().get(), 1);
        assert_eq!(ids.allocate().unwrap().get(), 2);
        assert_eq!(ids.next_raw(), Some(3));
    }

    #[test]
    fn reserve_imported_ids_never_rewinds() {
        let mut ids = IdAllocator::<LayerTag>::default();
        ids.reserve_through(LayerId::from_raw(99).unwrap());
        assert_eq!(ids.allocate().unwrap().get(), 100);
        ids.reserve_through(LayerId::from_raw(2).unwrap());
        assert_eq!(ids.allocate().unwrap().get(), 101);
    }

    #[test]
    fn exhaustion_does_not_wrap_or_reopen() {
        let mut ids = IdAllocator::<MeshTag>::new();
        ids.reserve_through(MeshId::from_raw(u64::MAX - 1).unwrap());
        assert_eq!(ids.allocate().unwrap().get(), u64::MAX);
        assert_eq!(ids.next_raw(), None);
        assert_eq!(ids.allocate(), Err(CoreError::IdExhausted));
        ids.reserve_through(MeshId::from_raw(1).unwrap());
        assert_eq!(ids.allocate(), Err(CoreError::IdExhausted));
    }

    #[test]
    fn importing_maximum_exhausts_allocator() {
        let mut ids = IdAllocator::<MaterialTag>::new();
        ids.reserve_through(MaterialId::from_raw(u64::MAX).unwrap());
        assert_eq!(ids.allocate(), Err(CoreError::IdExhausted));
    }

    #[test]
    fn separate_domains_are_independent() {
        let mut scenes = IdAllocator::<SceneTag>::new();
        let mut nodes = IdAllocator::<NodeTag>::new();
        assert_eq!(scenes.allocate().unwrap().get(), 1);
        assert_eq!(nodes.allocate().unwrap().get(), 1);
        assert_eq!(nodes.allocate().unwrap().get(), 2);
        assert_eq!(scenes.allocate().unwrap().get(), 2);
    }
}
