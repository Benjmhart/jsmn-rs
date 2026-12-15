CC ?= cc
CFLAGS ?= -O2 -std=c99 -Wall -Wextra -pedantic

ORACLES := target/c-oracle-default target/c-oracle-strict target/c-oracle-links target/c-oracle-strict-links
ITERATIONS ?= 2000
SAMPLES ?= 9

.PHONY: all test benchmark clean
all: $(ORACLES)

target/c-oracle-default: tests/c_oracle.c upstream/jsmn.h
	@mkdir -p target
	$(CC) $(CPPFLAGS) $(CFLAGS) -Iupstream tests/c_oracle.c -o $@ $(LDFLAGS)

target/c-oracle-strict: tests/c_oracle.c upstream/jsmn.h
	@mkdir -p target
	$(CC) $(CPPFLAGS) $(CFLAGS) -DJSMN_STRICT=1 -Iupstream tests/c_oracle.c -o $@ $(LDFLAGS)

target/c-oracle-links: tests/c_oracle.c upstream/jsmn.h
	@mkdir -p target
	$(CC) $(CPPFLAGS) $(CFLAGS) -DJSMN_PARENT_LINKS=1 -Iupstream tests/c_oracle.c -o $@ $(LDFLAGS)

target/c-oracle-strict-links: tests/c_oracle.c upstream/jsmn.h
	@mkdir -p target
	$(CC) $(CPPFLAGS) $(CFLAGS) -DJSMN_STRICT=1 -DJSMN_PARENT_LINKS=1 -Iupstream tests/c_oracle.c -o $@ $(LDFLAGS)

test: all
	cargo test -j 2

benches/c_bench: benches/c_bench.c upstream/jsmn.h
	$(CC) $(CPPFLAGS) $(CFLAGS) -Iupstream benches/c_bench.c -o $@ $(LDFLAGS)

benchmark: benches/c_bench
	cargo build --release -j 2 --example jsmn_bench
	./benches/c_bench benches/workload.json $(ITERATIONS) $(SAMPLES) > benches/results.txt
	./target/release/examples/jsmn_bench benches/workload.json $(ITERATIONS) $(SAMPLES) >> benches/results.txt
	@cat benches/results.txt

clean:
	cargo clean
	rm -f benches/c_bench
