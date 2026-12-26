use crate::value::{LightValue, Tag, INDEX_SIZE, TAG_SIZE, LENGTH_SIZE};

const CAPACITY: usize = 262144;
const FORWARDED: bool = true;
const NOT_FORWARDED: bool = false;
const FORWARDED_LENGTH: usize = 1;

#[derive(Default, Debug)]
pub struct Memory {
    pub permanent_space: Vec<u8>,
    pub functions: Vec<u8>,
    pub from_space: Vec<u8>,
    to_space: Vec<u8>,
    scan_pointer: usize,
    garbage_collect_threshold: usize,
}

impl Memory {
    pub fn new() -> Self {
        Self {
            from_space: Vec::with_capacity(CAPACITY),
            to_space: Vec::with_capacity(CAPACITY),
            garbage_collect_threshold: CAPACITY,
            ..Self::default()
        }
    }

    pub fn allocate(&mut self, size: usize, stack: &mut [LightValue]) {
        if self.from_space.len() + size >= self.garbage_collect_threshold {
            self.run_garbage_collection(stack);
            if self.from_space.len() + size >= self.garbage_collect_threshold {
                let memory_needed = std::cmp::max(self.from_space.capacity() + (self.from_space.capacity() >> 1), (self.from_space.len() + size) * 100 / 75) - self.from_space.capacity();
                self.from_space.reserve(memory_needed);
                self.to_space.reserve(memory_needed);
                self.garbage_collect_threshold = self.from_space.capacity() * 75 / 100
            }
        }
        self.from_space.resize(self.from_space.len() + size, 0);
    }

    pub fn push_to_heap(&mut self, length: &[u8], value: &[u8]) {
        self.from_space.push(NOT_FORWARDED as u8);
        self.from_space.extend_from_slice(length);
        self.from_space.extend_from_slice(value)
    }

    fn run_garbage_collection(&mut self, stack: &mut [LightValue]) {
        let (pointers, indices) = self.collect_live_pointers(stack);
        let new_pointers = self.garbage_collect(pointers);
        for (index, &value_index) in indices.iter().enumerate() {
            match &mut stack[value_index] {
                LightValue::StringHeapPointer(pointer) | LightValue::ArrayPointer(pointer) | LightValue::StructPointer(pointer) => {
                    *pointer = new_pointers[index];
                },
                _ => unreachable!(),
            };
        }
    }

    fn collect_live_pointers(&self, stack: &[LightValue]) -> (Vec<usize>, Vec<usize>) {
        let mut pointers = Vec::new();
        let mut indices = Vec::new();
        for (value_index, value) in stack.iter().enumerate() {
            match value {
                LightValue::StringHeapPointer(index) | LightValue::ArrayPointer(index) | LightValue::StructPointer(index) => {
                    pointers.push(*index);
                    indices.push(value_index);
                },
                _ => ()
            }
        }
        (pointers, indices)
    }

    fn garbage_collect(&mut self, pointers: Vec<usize>) -> Vec<usize> {
        let mut new_pointers = Vec::with_capacity(pointers.len());
        for pointer in pointers {
            let new_pointer = self.move_value(pointer);
            new_pointers.push(new_pointer);
        };
        self.update_old_pointers();
        std::mem::swap(&mut self.from_space, &mut self.to_space);
        self.to_space.clear();
        self.scan_pointer = 0;
        new_pointers
    }

    fn update_old_pointers(&mut self) {
        while self.scan_pointer < self.to_space.len() {
            let tag = self.to_space[self.scan_pointer];
            self.scan_pointer += TAG_SIZE + FORWARDED_LENGTH;
            self.update_memory(tag)
        }
    }

    fn update_array(&mut self, length: usize) {
        let end = self.scan_pointer + length;
        while self.scan_pointer < end {
            let tag = self.to_space[self.scan_pointer];
            self.scan_pointer += TAG_SIZE;
            self.update_memory(tag)
        }
    }

    fn update_memory(&mut self, tag: u8) {
        match tag {
            Tag::BOOLEAN => self.scan_pointer += Tag::BOOLEAN_SIZE,
            Tag::NIL => self.scan_pointer += Tag::NIL_SIZE,
            Tag::INTEGER => self.scan_pointer += Tag::INTEGER_SIZE,
            Tag::FLOAT => self.scan_pointer += Tag::FLOAT_SIZE,
            Tag::STRING_POINTER => self.scan_pointer += Tag::STRING_POINTER_SIZE,
            Tag::STRING => {
                let length = usize::from_le_bytes(self.to_space[self.scan_pointer..self.scan_pointer + LENGTH_SIZE].try_into().unwrap());
                self.scan_pointer += LENGTH_SIZE + length
            }
            Tag::ARRAY | Tag::STRUCT => {
                let length = usize::from_le_bytes(self.to_space[self.scan_pointer..self.scan_pointer + LENGTH_SIZE].try_into().unwrap());
                self.scan_pointer += LENGTH_SIZE;
                self.update_array(length);
            }
            Tag::STRING_HEAP_POINTER | Tag::ARRAY_POINTER | Tag::STRUCT_POINTER => {
                let pointer = usize::from_le_bytes(self.to_space[self.scan_pointer..self.scan_pointer + INDEX_SIZE].try_into().unwrap());
                let new_pointer = self.move_value(pointer);
                self.to_space[self.scan_pointer..self.scan_pointer + INDEX_SIZE].copy_from_slice(&new_pointer.to_le_bytes());
            }
            _ => unreachable!()
        }
    }

    fn move_value(&mut self, start: usize) -> usize {
        let is_forwarded = self.from_space[start] == FORWARDED as u8;
        if is_forwarded {
            let new_pointer = usize::from_le_bytes(self.from_space[start + FORWARDED_LENGTH..start + FORWARDED_LENGTH + LENGTH_SIZE].try_into().unwrap());
            return new_pointer
        }
        let length = usize::from_le_bytes(self.from_space[start + FORWARDED_LENGTH..start + FORWARDED_LENGTH + LENGTH_SIZE].try_into().unwrap());
        let new_pointer = self.to_space.len();
        self.to_space.extend_from_slice(&self.from_space[start..start + FORWARDED_LENGTH + LENGTH_SIZE + length]);
        self.from_space[start] = FORWARDED as u8;
        self.from_space[start + FORWARDED_LENGTH..start + FORWARDED_LENGTH + LENGTH_SIZE].copy_from_slice(&new_pointer.to_le_bytes());
        new_pointer
    }
}
