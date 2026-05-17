mod add;
mod archive;
mod extract_remove;
mod helpers;
mod index;

pub use add::{add_dir, add_file, add_path};
pub use archive::{create_archive, list_archive};
pub use extract_remove::{extract_one, remove_entry};
pub use index::{
    build_entry_index, index_has_dir, index_has_entry, index_has_file, index_insert_dir,
    index_insert_file,
};

#[cfg(test)]
mod tests;
