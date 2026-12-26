namespace cases {

int digit(char c) {
    return c - '0';  // finds
}

unsigned folded(char c) {
    return static_cast<unsigned>(c & 0x3F);  // finds
}

bool control(char c) {
    return c < 32;  // finds
}

bool quote(char c) {
    return c == '"';
}

unsigned byte(char c) {
    return static_cast<unsigned>(static_cast<unsigned char>(c)) & 0x3FU;
}

}  // namespace cases
