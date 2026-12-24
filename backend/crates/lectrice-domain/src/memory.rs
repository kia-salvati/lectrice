/// What this process and the ones it starts can still get. Past it the system ends a process without a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeMemory {
    /// Without moving anything to swap.
    pub ram_bytes: u64,
    /// With the free swap (Windows: the page file).
    pub with_swap_bytes: u64,
}

impl FreeMemory {
    /// The tighter of two limits that both hold.
    pub fn tighter(self, other: Self) -> Self {
        Self { ram_bytes: self.ram_bytes.min(other.ram_bytes), with_swap_bytes: self.with_swap_bytes.min(other.with_swap_bytes) }
    }
}

pub trait MemoryProbe: Send + Sync {
    /// `None` when the system can't tell.
    fn free_memory(&self) -> Option<FreeMemory>;
}
