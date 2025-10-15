> Geeks for geeks > [Generate bitonic sequence of length n from integers in a given range](www.geeksforgeeks.org/generate-bitonic-sequence-of-length-n-from-integers-in-a-given-range)

### Using Deque - O(n) time and O(n) space
> The idea is to start with r-1, then the maximum value r at the peak, then build the sequence by strategically adding elements from the range [l, r] in a way that maintains the bitonic property, using a deque data structure to efficiently build both the increasing and decreasing portions.

### Step by step approach:

1. Check if n > (r-l)*2+1, if true return [-1] as it's impossible.
2. Start with r-1 as it is the maximum value less than peak value r.
3. While the size of deque is less than n:
    - Add decreasing elements from r down to l at the tail of deque.
    - Add increasing elements from r-2 down to L at the head of deque.
4. Convert the deque into array.

## Definitions
1. We are using [tokio](https://tokio.rs/) to create rest api

## How to run
1. [Install Rust](https://rust-lang.org/tools/install/)

2. Clone this repository

3. Build (the dependencies from Cargo.toml will be installed automaticcaly)
```
cargo build
```

4. Install Redis (I recommend using Docker for that, but install as you prefer).

## How to Run

1. Start Redis

2. Run project
```
cargo run
```

## How to test

1. Get Endpoint with parameters to generate result

```
curl --location 'http://localhost:3000/bitonic?n=5&l=3&r=10' \
--header 'Content-Type: application/json'
```

2. Return all cached results
```
curl --location 'http://localhost:3000/bitonic/cache' \
--header 'Content-Type: application/json'
```



