# JZero compiler — Complete Project Context

## Project Identity

**Author:** Roberto de Souza — `rabbittrix@hotmail.com`

**The JZero compiler** is a revolutionary Ahead-of-Time (AOT) compiler written entirely in Rust from scratch, designed to transform Java code (from legacy JSP systems to modern Java 21+) into native binaries with mathematical guarantees of memory safety, zero garbage collection, and deterministic execution.

**Motto**: "Zero GC. Zero Copy. Zero Overhead. Zero JVM."

## Core Philosophy

1. **No Runtime Overhead**: No JVM required on target machines - true standalone native binaries
2. **Mathematical Correctness**: Formal verification of memory safety and execution contracts using Rust's type system
3. **Legacy Migration Path**: Extract business logic from coupled JSPs without full rewrites
4. **Performance Predictability**: Eliminate GC pauses, memory leaks, and thread contention
5. **From Scratch**: Everything built from the ground up in Rust - no reliance on existing JVM tooling

## The Execution Contract (Core Innovation)

The JZero compiler implements a strict **Execution Contract** inspired by modern bytecode design principles:

### 1. Direct Views of Owned Data (Zero-Copy)

- Compiled code operates directly on owned buffers (network I/O, Kafka messages, shared memory)
- No copying between JVM heap and native memory
- Buffer views carry: owner reference, offset, extent, element representation, rights, and validity conditions
- Native compiler turns valid views into direct loads/stores when effects preserve conditions

### 2. Memory Facts as Execution Agreement

- Compile-time proofs of memory ownership, lifetimes, and aliasing
- Selected facts travel to the runtime: symbolic roots, views, checked input obligations, exact effects
- Runtime doesn't need to rediscover properties the compiler already proved
- Facts have identity, preconditions, scope, and invalidation rules

### 3. Recoverable Transitions

- Safe fallback between compiled and dynamic code paths
- Exact continuation state preserved when checks fail (values computed, effects committed)
- Guards placed before mutation to avoid replaying entire operations
- Mixed execution (compiled + legacy) during gradual migration

### 4. AOT Plans and Optional Target Variants

- Heavy offline optimization with optional target variants
- Some choices portable, others depend on CPU features, cache behavior, ABI
- Runtime selects and legalizes only what applies
- Metadata binds to final function identity - linking/optimizing after metadata generation remaps affected coordinates

## Problem Statement & Solutions

### Legacy JSP Systems

**Challenge**: Thousands of enterprise systems have business logic embedded in JSP files:

- Impossible to test independently
- Tightly coupled to presentation layer
- Resistant to modernization
- Performance bottlenecks due to runtime interpretation

**JZero compiler solution**:

1. **JSP Logic Extraction**: Parse JSPs and separate business logic from presentation
2. **Automatic Refactoring**: Generate clean service layers from extracted logic
3. **AOT Compilation**: Compile extracted logic to native binaries
4. **Gradual Migration**: Allow mixed execution (compiled + legacy) during transition

### Modern Java Performance Issues

**Challenge**: Even modern Java suffers from:

- GC pauses affecting P99 latency
- Memory overhead from object headers and padding
- Thread contention in high-concurrency scenarios
- Slow cold starts in cloud environments

**JZero compiler solution**:

- Compile-time memory layout optimization (Structural Shadow-Classing)
- Stack allocation for short-lived objects (escape analysis)
- Zero-copy serialization for Kafka/network I/O
- Sub-millisecond startup times
- M:N green threads (KB per task vs MB per OS thread)

## Technical Architecture

┌─────────────────────────────────────────────────────────────┐
│ Source Code │
│ (Java / JSP / Legacy Code) │
└────────────────────┬────────────────────────────────────────┘
│
▼
┌─────────────────────────────────────────────────────────────┐
│ Frontend (Rust) │
│ ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐ │
│ │ Lexer │→ │ Parser │→ │ AST │→ │ Type │ │
│ │(chumsky) │ │(chumsky) │ │ │ │ Checking │ │
│ └──────────┘ └──────────┘ └──────────┘ └──────────┘ │
└────────────────────┬────────────────────────────────────────┘
│
▼
┌─────────────────────────────────────────────────────────────┐
│ Middle-End (Rust) │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ IR (Intermediate Representation) │ │
│ │ - SSA Form │ │
│ │ - Control Flow Graph │ │
│ │ - Memory Facts & Ownership Proofs │ │
│ └──────────────────────┬───────────────────────────────┘ │
│ │ │
│ ▼ │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ Optimization Passes │ │
│ │ - Escape Analysis │ │
│ │ - Dead Code Elimination │ │
│ │ - Inline Expansion │ │
│ │ - Loop Unrolling │ │
│ │ - Zero-Copy Buffer Optimization │ │
│ └──────────────────────┬───────────────────────────────┘ │
└─────────────────────────┼───────────────────────────────────┘
│
▼
┌─────────────────────────────────────────────────────────────┐
│ Backend (Cranelift) │
│ ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐ │
│ │ Register │→ │ Instruction│→ │ Machine │→ │ Native │ │
│ │ Allocation│ │ Selection │ │ Code │ │ Binary │ │
│ └──────────┘ └──────────┘ └──────────┘ └──────────┘ │
└────────────────────┬────────────────────────────────────────┘
│
▼
┌─────────────────────────────────────────────────────────────┐
│ Runtime (Minimal) │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ - Arena Allocator (bumpalo-style) │ │
│ │ - M:N Thread Scheduler (green threads) │ │
│ │ - Async I/O (io_uring / IOCP) │ │
│ │ - Zero-Copy Network Buffers │ │
│ └──────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────┘

## Repository Structure

jzero/
├── README.md
├── ARCHITECTURE.md
├── CONTRIBUTING.md
├── ROADMAP.md
├── CONTRACT.md # Execution Contract specification
├── LICENSE
├── Cargo.toml (workspace)
├── crates/
│ ├── jzero-lexer/ # Tokenizer
│ ├── jzero-parser/ # Parser (chumsky-based)
│ ├── jzero-ast/ # AST definitions
│ ├── jzero-types/ # Type system and checking
│ ├── jzero-ir/ # Intermediate representation
│ ├── jzero-optimizer/ # Optimization passes
│ ├── jzero-codegen/ # Cranelift backend
│ ├── jzero-runtime/ # Minimal runtime (no_std)
│ ├── jzero-arena/ # Arena allocator
│ ├── jzero-scheduler/ # M:N thread scheduler
│ ├── jzero-lsp/ # Language Server Protocol
│ ├── jzero-jsp-migrator/ # JSP extraction tool
│ └── jzero-cli/ # Command-line interface
├── tests/
│ ├── unit/
│ ├── integration/
│ └── benchmarks/
├── examples/
│ ├── hello-world/
│ ├── kafka-consumer/
│ └── jsp-migration-demo/
└── docs/
├── specification/
├── migration-guide/
└── performance-tuning/


## Development Phases (24-Month Roadmap)

### Phase 1: Foundation (Months 1-3)
- Rust project structure with cargo workspaces
- Lexer/Parser using chumsky for Java subset
- AST representation with spans
- Basic type checking and validation
- Simple IR in SSA form
- Hello World compilation to native binary

**Success Criteria**: Compile "Hello World" Java to native binary, runs on Linux x86_64, compilation < 1 second

### Phase 2: Memory Model (Months 4-6)
- Arena allocator implementation (bumpalo-style)
- Ownership and borrowing analysis (Rust-inspired)
- Escape analysis for stack allocation
- Zero-copy buffer views
- Compile-time lifetime proofs
- Memory safety verification

**Success Criteria**: Arena allocation 10x faster than JVM heap, zero-copy buffer access, 50% memory reduction

### Phase 3: Code Generation (Months 7-9)
- Integration with Cranelift backend
- Native code generation for x86_64 and ARM64
- Inline optimization and loop unrolling
- Function inlining and dead code elimination
- SIMD vectorization for numeric operations
- Benchmark suite comparing vs JVM

**Success Criteria**: Within 10% of hand-written Rust performance, P99 latency < 1ms, startup < 10ms

### Phase 4: JSP Migration Tool (Months 10-12)
- JSP parser (HTML + Java scriptlets + EL expressions)
- Business logic extraction algorithm
- Automatic service layer generation
- Template engine for presentation separation
- Migration report generator
- Gradual deployment strategy

**Success Criteria**: 90% of business logic automatically extractable, generated code compiles with the JZero compiler

### Phase 5: Runtime and Ecosystem (Months 13-15)
- Minimal runtime (no_std compatible)
- M:N thread scheduler (green threads)
- Async I/O with io_uring (Linux) / IOCP (Windows)
- Kafka client with zero-copy deserialization
- HTTP server with native TLS 1.3
- Integration with existing Java libraries (via FFI stubs)

**Success Criteria**: 1M concurrent connections < 1GB memory, HTTP 2x faster than Netty, Kafka 300k msg/s

### Phase 6: Language Server Protocol (Months 16-18)
- LSP implementation in Rust
- VS Code extension
- IntelliJ IDEA plugin
- Eclipse integration
- Real-time error checking and autocomplete
- Refactoring tools

**Success Criteria**: Same developer experience as Java, real-time compilation feedback

### Phase 7: Advanced Optimizations (Months 19-21)
- Profile-guided optimization (PGO)
- Link-time optimization (LTO)
- Custom allocators per workload type
- Specialized code paths for common patterns
- Formal verification of critical sections
- Performance regression testing

**Success Criteria**: Formal proof of memory safety, zero-downtime deployments

### Phase 8: Enterprise Features (Months 22-24)
- Hot code reloading (for development)
- Debug symbols and stack traces
- Integration with observability tools (Prometheus, Grafana)
- Container optimization (minimal Docker images)
- Cloud-native deployment guides
- Migration case studies

**Success Criteria**: 10+ production deployments, documented 50%+ cost reduction

## Mathematical Foundations

### Type Theory for Safety
- **Linear Types**: Ensure resources are used exactly once (no leaks, no double-free)
- **Dependent Types**: Encode invariants in the type system (e.g., "this buffer is exactly 1024 bytes")
- **Algebraic Effects**: Model control flow (exceptions, async, generators) as composable effects
- **Category Theory**: Ensure composition laws for transformations and optimizations

### Formal Verification
- **Memory Safety Proofs**: Prove that all memory accesses are within bounds
- **Lifetime Guarantees**: Prove that no dangling references exist
- **Concurrency Safety**: Prove absence of data races
- **Numerical Correctness**: Prove floating-point operations match IEEE 754

### Performance Mathematics
- **Amortized Analysis**: Prove O(1) amortized cost for arena allocations
- **Cache Locality Optimization**: Minimize cache misses through data layout
- **Instruction-Level Parallelism**: Maximize CPU pipeline utilization
- **Information Theory**: Minimize entropy in memory layouts (compression)

## Key Differentiators vs JVM

| Aspect | JVM | JZero compiler |
|--------|-----|-------|
| Startup Time | Seconds | Milliseconds |
| Memory Overhead | High (object headers, GC metadata) | Minimal (direct memory layout) |
| GC Pauses | Unpredictable (ms to seconds) | Zero (deterministic deallocation) |
| Thread Model | 1:1 OS threads (MB each) | M:N green threads (KB each) |
| Cold Start | Slow (JIT warmup) | Instant (AOT compiled) |
| Binary Size | Requires JRE (~200MB) | Standalone (~5-20MB) |

## Performance Targets

- **Startup Time**: < 10ms for typical microservice
- **Memory Usage**: 50% reduction vs equivalent JVM application
- **P99 Latency**: < 1ms for Kafka message processing
- **Throughput**: 2x improvement for CPU-bound workloads
- **Binary Size**: < 20MB for typical application
- **JSP Extraction**: 90% of business logic automatically extractable
- **Compilation Speed**: < 5 seconds for 100k LOC

## Code Examples

### Hello World

java
// HelloWorld.java
public class HelloWorld {
public static void main(String[] args) {
System.out.println("Hello, JZero compiler!");
}
}

```bash
$ jzero compile HelloWorld.java -o hello
$ ./hello
Hello, JZero compiler!

Kafka Consumer with Zero-Copy

@JZeroApplication
public class KafkaConsumer {
    
    @KafkaListener(topic = "orders")
    @ZeroCopy  // Direct buffer access, no deserialization overhead
    public void processOrder(View<ByteBuffer> message) {
        // Parse directly from network buffer
        Order order = Order.parseFrom(message);
        
        // Process without copying
        orderService.validate(order);
        
        // Log with zero allocation
        logger.info("Processed order: {}", order.getId());
    }
}

Arena Allocation
@JZeroApplication
public class RequestHandler {
    
    @ArenaScope(REQUEST)  // All allocations freed at request end
    public Response handleRequest(Request req) {
        // These allocations are in the request arena
        UserData user = userService.findById(req.getUserId());
        TransactionLog log = new TransactionLog();
        
        // No GC, no individual deallocation needed
        // Entire arena freed automatically
        return Response.success(user);
    }
}

JSP Migration Example
Before (Coupled JSP):
<%@ page import="com.example.User" %>
<html>
<body>
  <%
    User user = userService.findById(request.getId());
    if (user.isActive()) {
      userService.updateLastLogin(user.getId());
    }
  %>
  <h1>Welcome, <%= user.getName() %></h1>
</body>
</html>

After (JZero compiler migration):
UserService.java (Compiled AOT):
@JZeroService
public class UserService {
    public User findById(Long id) { ... }
    public void updateLastLogin(Long id) { ... }
}

welcome.html (Pure Template):
<h1>Welcome, {{user.name}}</h1>

Development Guidelines
Code Quality
100% Rust: No C/C++ dependencies except for Cranelift
Minimize Unsafe: Use formal proofs where possible
Comprehensive Tests: > 90% code coverage
Documentation: Every public API documented with examples
Benchmarks: Performance regression tests in CI
Commit Strategy
Single Maintainer: Only project owner can commit
Atomic Commits: Each commit should be a complete, working unit
Semantic Versioning: Follow SemVer for releases
Changelog: Maintain CHANGELOG.md with every release
Mathematical Rigor
Type-Level Programming: Use Rust's type system to encode invariants
Property-Based Testing: Use proptest for exhaustive testing
Formal Specifications: Write proofs for critical algorithms
Performance Proofs: Amortized analysis for all data structures
Immediate Next Steps
Initialize Rust workspace with all crate stubs
Implement basic lexer for Java subset
Create AST representation
Build simple parser that can read "Hello World" Java program
Generate minimal native binary using Cranelift
Write comprehensive README with architecture diagrams
Define the exact Java subset supported in Phase 1 (CONTRACT.md)
Design memory layout strategy for objects
Plan migration path for typical JSP application
Document limitations compared to full JVM
Questions to Answer in Documentation
What is the exact Java subset supported in Phase 1?
How do we handle Java's null vs Rust's Option?
What is the memory layout strategy for objects?
How do we ensure binary compatibility with existing Java libraries?
What is the migration path for a typical JSP application?
How do we handle reflection and dynamic class loading?
What are the limitations compared to full JVM?
How do we debug compiled binaries?
Success Metrics
Performance Benchmarks
Memory Allocation: 10x faster than JVM (arena vs GC)
Startup Time: 500x faster than JVM (AOT vs JIT warmup)
Kafka Processing: 3x throughput (zero-copy vs serialization)
HTTP Requests: 2x throughput (green threads vs OS threads)
Migration Success
10+ production deployments
Documented 50%+ cost reduction
Active community adoption
Comprehensive case studies
Note: This prompt establishes the complete context for JZero compiler development. All code, documentation, and decisions should align with these principles and phases. The project is built from scratch in Rust, with mathematical rigor, to solve the fundamental problems that have plagued Java for 25+ years.

