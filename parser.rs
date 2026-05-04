use std::arch::x86_64::{_mm256cpmeq_epi8, _mm256_set1_epi8, _mm256_cmpeq_epi8, _mm256_movemask_epi8, _tzcnt_u32};

enum Tags { //tags the browser handles
    DIV,
    SPAN,
    HTML,
    BODYM
    P,
    A,
    IMG,
    BR
}

// fn parser() { //this parser should take raw html and output some RRPG
// }

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn indexer(character: u8, mut file: &[u8]) -> Vec<usize> { // gets the indexes of the relevant item
        //load file
        let mut indices = Vec::with_capacity(file.len() / 64);
        let mut offset = 0;
        while offset+32 <= file.len() {
            let chunk = _mm256_loadu_si256(file.as_ptr().add(offset) as *const __m256i);

            let the_lt = _mm256_set1_epi8(character as i8);
            let match_mask = _mm256_cmpeq_epi8(chunk, the_lt);
            let bitmask = _mm256_movemask_epi8(match_mask) as u32;

            while (bitmask != 0) {
                let index = _tzcnt_u32(b) as usize;
                indices.push(offset+index);
                bitmask &= bitmask -1;
            }
            offset += 32;
        }
    // Handle the remainder
    for i in offset..file.len() {
        if file[i] == character {
            indices.push(i);
        }
    }
    indices

}