// use std::arch::x86_64::{_mm256cpmeq_epi8, _mm256_set1_epi8, _mm256_cmpeq_epi8, _mm256_movemask_epi8, _tzcnt_u32, __m256i};
use std::fs;
use std::arch::x86_64::*;


#[derive(Debug)]
enum Tags { //tags the browser handles
    DIV,
    SPAN,
    HTML,
    BODYM,
    P,
    A,
    IMG,
    BR
}


#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
pub unsafe fn indexer(character: u8, file: &[u8]) -> Vec<usize> { // gets the indexes of the relevant item
    let mut indices = Vec::with_capacity(file.len() / 64);
    let mut offset = 0;
    while offset+32 <= file.len() {
        let chunk = _mm256_loadu_si256(file.as_ptr().add(offset) as *const __m256i);
        let the_lt = _mm256_set1_epi8(character as i8);
        let match_mask = _mm256_cmpeq_epi8(chunk, the_lt);
        let mut bitmask = _mm256_movemask_epi8(match_mask) as u32;

        while bitmask != 0 {
            let index = _tzcnt_u32(bitmask) as usize;
            indices.push(offset+index);
            bitmask &= bitmask -1;
        }
        offset += 32;
    }
    // remainder
    for i in offset..file.len() {
        if file[i] == character {
            indices.push(i);
        }
    }
    indices

}


fn main() {
let file_path = "./src/simd_test.html";
    let file_content = fs::read(file_path).expect("Could not read file");

    if is_x86_feature_detected!("avx2") { //check
        unsafe {
            let results = indexer(b'<', &file_content);
            println!("Found '<' at indices: {:?}", results);
        }
    } else {
        println!("AVX2 not supported on this CPU.");
    }
}