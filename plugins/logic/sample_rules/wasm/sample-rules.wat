(module $sample_rules
  (type $init_result (func (param i32) (result i32)))
  (type $shutdown_result (func (result i32)))
  (type $evaluate_result (func (param i64 i32) (result i32)))
  
  (func $init (export "init") (type $init_result)
    i32.const 0
  )
  
  (func $shutdown (export "shutdown") (type $shutdown_result)
    i32.const 0
  )
  
  (func $evaluate (export "evaluate") (type $evaluate_result)
    i32.const 0
  )
  
  (memory (export "memory") 1)
)
