(module $dummy_io_adapter
  (type $init_result (func (param i32) (result i32)))
  (type $shutdown_result (func (result i32)))
  (type $tick_void (func))
  
  (func $init (export "init") (type $init_result)
    i32.const 0
  )
  
  (func $tick (export "tick") (type $tick_void)
  )
  
  (func $shutdown (export "shutdown") (type $shutdown_result)
    i32.const 0
  )
  
  (memory (export "memory") 1)
)
