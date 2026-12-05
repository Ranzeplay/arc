link Arc::Std::Compilation;
link Arc::Std::Console;

namespace Program {
    public group Master {
        public field var a: int;
    }

    public group Slave : Master {
        public func f(var self: Slave): int {
            return self.a;
        }

        public constructor(var self: Slave): none {
            self.a = 42;

            return;
        }
    }

    @Entrypoint
    public func main(var args: string[]): int {
        var s: Slave = new Slave();

        call PrintInteger(s.a);

        return 0;
    }
}
