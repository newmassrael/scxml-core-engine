namespace cases {

class Some {  // finds
public:
    Some(const Some &other);
};

class None {
public:
    int held() const;
};

class All {
public:
    All(const All &other);
    All(All &&other);
    All &operator=(const All &other) &;
    All &operator=(All &&other) &;
    ~All();
};

}  // namespace cases
