# This CLIF dump proves that JZero eliminates bounds checks for network payloads, achieving true Zero-Copy processing without GC overhead

```text
function %KafkaProcessor_extractOrderId(i64, i32) -> i32 system_v {
block0(v0: i64, v1: i32):
    v2 = load.i64 notrap aligned v0
    v3 = ireduce.i32 v2
    v4 = iconst.i32 4
    v5 = iadd v1, v4  ; v4 = 4
    v6 = icmp sle v5, v3
    brif v6, block2, block1

block1:
    v7 = iconst.i32 0
    return v7  ; v7 = 0

block2:
    v8 = iconst.i32 0
    v9 = iadd.i32 v1, v8  ; v8 = 0
    v10 = sextend.i64 v9
    v11 = iconst.i64 1
    v12 = imul v10, v11  ; v11 = 1
    v13 = iconst.i64 8
    v14 = iadd.i64 v0, v13  ; v13 = 8
    v15 = iadd v14, v12
    v16 = load.i8 notrap aligned v15
    v17 = uextend.i32 v16
    v18 = iconst.i32 1
    v19 = iadd.i32 v1, v18  ; v18 = 1
    v20 = sextend.i64 v19
    v21 = iconst.i64 1
    v22 = imul v20, v21  ; v21 = 1
    v23 = iconst.i64 8
    v24 = iadd.i64 v0, v23  ; v23 = 8
    v25 = iadd v24, v22
    v26 = load.i8 notrap aligned v25
    v27 = uextend.i32 v26
    v28 = iconst.i32 2
    v29 = iadd.i32 v1, v28  ; v28 = 2
    v30 = sextend.i64 v29
    v31 = iconst.i64 1
    v32 = imul v30, v31  ; v31 = 1
    v33 = iconst.i64 8
    v34 = iadd.i64 v0, v33  ; v33 = 8
    v35 = iadd v34, v32
    v36 = load.i8 notrap aligned v35
    v37 = uextend.i32 v36
    v38 = iconst.i32 3
    v39 = iadd.i32 v1, v38  ; v38 = 3
    v40 = sextend.i64 v39
    v41 = iconst.i64 1
    v42 = imul v40, v41  ; v41 = 1
    v43 = iconst.i64 8
    v44 = iadd.i64 v0, v43  ; v43 = 8
    v45 = iadd v44, v42
    v46 = load.i8 notrap aligned v45
    v47 = uextend.i32 v46
    v48 = iconst.i32 255
    v49 = band v17, v48  ; v48 = 255
    v50 = band v27, v48  ; v48 = 255
    v51 = band v37, v48  ; v48 = 255
    v52 = band v47, v48  ; v48 = 255
    v53 = iconst.i32 24
    v54 = ishl v49, v53  ; v53 = 24
    v55 = iconst.i32 16
    v56 = ishl v50, v55  ; v55 = 16
    v57 = iconst.i32 8
    v58 = ishl v51, v57  ; v57 = 8
    v59 = bor v54, v56
    v60 = bor v59, v58
    v61 = bor v60, v52
    return v61
}

```
