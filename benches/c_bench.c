#define _POSIX_C_SOURCE 200809L
#include "jsmn.h"

#include <stdio.h>
#include <stdlib.h>
#include <time.h>

#define TOKEN_CAPACITY 16384
static volatile unsigned long long checksum;

static double now_seconds(void) {
    struct timespec time;
    clock_gettime(CLOCK_MONOTONIC, &time);
    return (double)time.tv_sec + (double)time.tv_nsec / 1000000000.0;
}

static unsigned char *read_input(const char *path, size_t *length) {
    FILE *file = fopen(path, "rb");
    unsigned char *input;
    if (file == NULL) return NULL;
    if (fseek(file, 0, SEEK_END) != 0) return NULL;
    *length = (size_t)ftell(file);
    if (fseek(file, 0, SEEK_SET) != 0) return NULL;
    input = (unsigned char *)malloc(*length + 1);
    if (input == NULL) return NULL;
    if (fread(input, 1, *length, file) != *length) return NULL;
    input[*length] = '\0';
    fclose(file);
    return input;
}

static unsigned long long token_checksum(const jsmntok_t *tokens, int count) {
    int index;
    unsigned long long sum = 0;
    for (index = 0; index < count; ++index) {
        sum += (unsigned long long)(tokens[index].type + tokens[index].start + tokens[index].end + tokens[index].size);
    }
    return sum;
}

static void run_samples(const char *operation, const unsigned char *input, size_t length, jsmntok_t *tokens, size_t iterations, size_t samples, int count_only) {
    size_t sample;
    for (sample = 0; sample < samples; ++sample) {
        size_t iteration;
        double start = now_seconds();
        checksum = 0;
        for (iteration = 0; iteration < iterations; ++iteration) {
            jsmn_parser parser;
            int result;
            jsmn_init(&parser);
            result = count_only
                ? jsmn_parse(&parser, (const char *)input, length, NULL, 0)
                : jsmn_parse(&parser, (const char *)input, length, tokens, TOKEN_CAPACITY);
            if (result < 0) abort();
            checksum += count_only ? (unsigned long long)result : token_checksum(tokens, result);
        }
        printf("c,%s,%.9f,%zu,%llu\n", operation, now_seconds() - start, iterations, checksum);
    }
}

int main(int argc, char **argv) {
    size_t length;
    size_t iterations;
    size_t samples;
    unsigned char *input;
    jsmntok_t *tokens;
    if (argc != 4) {
        fprintf(stderr, "usage: %s WORKLOAD ITERATIONS SAMPLES\n", argv[0]);
        return 2;
    }
    iterations = (size_t)strtoull(argv[2], NULL, 10);
    samples = (size_t)strtoull(argv[3], NULL, 10);
    input = read_input(argv[1], &length);
    tokens = (jsmntok_t *)calloc(TOKEN_CAPACITY, sizeof(*tokens));
    if (input == NULL || tokens == NULL || iterations == 0 || samples == 0) return 3;
    run_samples("parse", input, length, tokens, iterations, samples, 0);
    run_samples("count", input, length, tokens, iterations, samples, 1);
    free(tokens);
    free(input);
    return 0;
}
