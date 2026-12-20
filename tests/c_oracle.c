/* C reference process for safe subprocess-based differential testing. */
#define _POSIX_C_SOURCE 200809L
#include "jsmn.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int hex_digit(char input) {
    if (input >= '0' && input <= '9') return input - '0';
    if (input >= 'a' && input <= 'f') return input - 'a' + 10;
    if (input >= 'A' && input <= 'F') return input - 'A' + 10;
    return -1;
}

static unsigned char *decode_hex(char *text, size_t *length) {
    size_t digits = strlen(text);
    size_t i;
    unsigned char *bytes;
    if (strcmp(text, "-") == 0) digits = 0;
    if (digits % 2 != 0) return NULL;
    *length = digits / 2;
    bytes = (unsigned char *)malloc(*length + 1);
    if (bytes == NULL) return NULL;
    for (i = 0; i < *length; ++i) {
        int high = hex_digit(text[i * 2]);
        int low = hex_digit(text[i * 2 + 1]);
        if (high < 0 || low < 0) { free(bytes); return NULL; }
        bytes[i] = (unsigned char)((high << 4) | low);
    }
    bytes[*length] = '\0';
    return bytes;
}

static void snapshot(int result, const jsmn_parser *parser, const jsmntok_t *tokens) {
    unsigned int index;
    printf("R %d %u %u %d", result, parser->pos, parser->toknext, parser->toksuper);
    for (index = 0; index < parser->toknext; ++index) {
        const jsmntok_t *token = &tokens[index];
        printf(";%d,%d,%d,%d", (int)token->type, token->start, token->end, token->size);
#ifdef JSMN_PARENT_LINKS
        printf(",%d", token->parent);
#else
        printf(",-99");
#endif
    }
    putchar('\n');
}

int main(int argc, char **argv) {
    char *line = NULL;
    size_t capacity = 0;
    ssize_t read;
    int incremental;
    int count_only;
    unsigned int token_capacity;
    if (argc != 3) return 2;
    setvbuf(stdout, NULL, _IOLBF, 0);
    incremental = strcmp(argv[1], "incremental") == 0;
    count_only = strcmp(argv[1], "count") == 0;
    if (!incremental && !count_only && strcmp(argv[1], "parse") != 0) return 2;
    token_capacity = (unsigned int)strtoul(argv[2], NULL, 10);

    while ((read = getline(&line, &capacity, stdin)) >= 0) {
        size_t length = 0;
        size_t i;
        unsigned char *input;
        jsmn_parser parser;
        jsmntok_t *tokens;
        int result = 0;
        while (read > 0 && (line[read - 1] == '\n' || line[read - 1] == '\r')) line[--read] = '\0';
        input = decode_hex(line, &length);
        if (input == NULL) { free(line); return 3; }
        tokens = (jsmntok_t *)calloc(token_capacity == 0 ? 1 : token_capacity, sizeof(*tokens));
        if (tokens == NULL) { free(input); free(line); return 4; }
        jsmn_init(&parser);
        if (count_only) {
            result = jsmn_parse(&parser, (const char *)input, length, NULL, 0);
        } else if (incremental) {
            putchar('I');
            if (length == 0) {
                result = jsmn_parse(&parser, (const char *)input, length, tokens, token_capacity);
                printf(" %d", result);
            }
            for (i = 1; i <= length; ++i) {
                result = jsmn_parse(&parser, (const char *)input, i, tokens, token_capacity);
                printf(" %d", result);
            }
            printf("|");
        } else {
            result = jsmn_parse(&parser, (const char *)input, length, tokens, token_capacity);
        }
        snapshot(result, &parser, tokens);
        free(tokens);
        free(input);
    }
    free(line);
    return ferror(stdin) ? 5 : 0;
}
