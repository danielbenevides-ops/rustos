use std::collections::HashMap;
use anyhow::Result;
use crate::{Device, DeviceDb};

pub type BuiltinFn = Box<dyn Fn(&mut BuiltinContext) -> Result<i32> + Send + Sync>;

pub struct BuiltinContext<'a> {
    pub device: Option<&'a mut Device>,
    pub db: &'a DeviceDb,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
}

pub struct BuiltinCommand {
    pub name: String,
    pub func: BuiltinFn,
    pub description: String,
}

pub struct BuiltinRegistry {
    builtins: HashMap<String, BuiltinCommand>,
}

impl BuiltinRegistry {
    pub fn new() -> Self {
        let mut registry = Self {
            builtins: HashMap::new(),
        };
        registry.register_builtins();
        registry
    }

    fn register_builtins(&mut self) {
        self.register("hwdb", BuiltinCommand {
            name: "hwdb".to_string(),
            func: Box::new(builtin_hwdb),
            description: "Query hardware database".to_string(),
        });
        self.register("settle", BuiltinCommand {
            name: "settle".to_string(),
            func: Box::new(builtin_settle),
            description: "Wait for udev queue to empty".to_string(),
        });
        self.register("trigger", BuiltinCommand {
            name: "trigger".to_string(),
            func: Box::new(builtin_trigger),
            description: "Trigger uevents for devices".to_string(),
        });
        self.register("info", BuiltinCommand {
            name: "info".to_string(),
            func: Box::new(builtin_info),
            description: "Query device information".to_string(),
        });
        self.register("test", BuiltinCommand {
            name: "test".to_string(),
            func: Box::new(builtin_test),
            description: "Simulate udev rules processing".to_string(),
        });
        self.register("control", BuiltinCommand {
            name: "control".to_string(),
            func: Box::new(builtin_control),
            description: "Control udev daemon".to_string(),
        });
    }

    fn register(&mut self, name: &str, cmd: BuiltinCommand) {
        self.builtins.insert(name.to_string(), cmd);
    }

    pub fn get(&self, name: &str) -> Option<&BuiltinCommand> {
        self.builtins.get(name)
    }

    pub fn execute(&self, name: &str, ctx: &mut BuiltinContext) -> Result<i32> {
        if let Some(cmd) = self.builtins.get(name) {
            (cmd.func)(ctx)
        } else {
            anyhow::bail!("Unknown builtin: {}", name);
        }
    }

    pub fn list(&self) -> Vec<&str> {
        self.builtins.keys().map(|s| s.as_str()).collect()
    }
}

fn builtin_hwdb(ctx: &mut BuiltinContext) -> Result<i32> {
    if ctx.args.len() < 2 {
        eprintln!("Usage: hwdb <modalias>|--query=<modalias>");
        return Ok(1);
    }
    println!("hwdb: query not fully implemented");
    Ok(0)
}

fn builtin_settle(ctx: &mut BuiltinContext) -> Result<i32> {
    println!("settle: waiting for udev queue to empty (not implemented)");
    Ok(0)
}

fn builtin_trigger(ctx: &mut BuiltinContext) -> Result<i32> {
    if ctx.args.len() < 2 {
        eprintln!("Usage: trigger [options]");
        return Ok(1);
    }
    println!("trigger: not fully implemented");
    Ok(0)
}

fn builtin_info(ctx: &mut BuiltinContext) -> Result<i32> {
    if ctx.args.len() < 2 {
        eprintln!("Usage: info [options] <device>");
        return Ok(1);
    }
    let device_path = &ctx.args[1];
    if let Some(device) = ctx.db.get_by_devpath(device_path) {
        println!("P: {}", device.props.devpath);
        println!("N: {}", device.props.devname.as_deref().unwrap_or(""));
        println!("S: {}", device.props.subsystem);
        println!("E: ACTION={}", device.props.action);
        for (k, v) in &device.props.properties {
            println!("E: {}={}", k, v);
        }
    } else {
        eprintln!("Device not found: {}", device_path);
        return Ok(1);
    }
    Ok(0)
}

fn builtin_test(ctx: &mut BuiltinContext) -> Result<i32> {
    if ctx.args.len() < 2 {
        eprintln!("Usage: test <subsystem> <devpath>");
        return Ok(1);
    }
    println!("test: simulate rules for {} {}", ctx.args[0], ctx.args[1]);
    Ok(0)
}

fn builtin_control(ctx: &mut BuiltinContext) -> Result<i32> {
    if ctx.args.len() < 2 {
        eprintln!("Usage: control <command>");
        return Ok(1);
    }
    println!("control: {}", ctx.args[1]);
    Ok(0)
}