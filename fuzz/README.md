# jsmn-rs differential fuzz target

Run the C-oracle differential target on the checked-in seed corpus and dictionary:
cargo +nightly fuzz run differential ../../../corpora/jsmn-rs/seeds -- -dict=../../../corpora/jsmn-rs/jsmn-rs.dict
