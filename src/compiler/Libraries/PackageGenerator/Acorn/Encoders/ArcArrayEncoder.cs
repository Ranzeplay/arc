namespace Arc.Compiler.PackageGenerator.Acorn.Encoders
{
    internal static class ArcArrayEncoder
    {
        public static IEnumerable<byte> SerializeArray(IEnumerable<long> array)
        {
            return [
                ..BitConverter.GetBytes((long)array.Count()),
                ..array.Select(BitConverter.GetBytes).SelectMany(x => x)
                ];
        }
        
        public static IEnumerable<byte> SerializeArray(IEnumerable<ulong> array)
        {
            return [
                ..BitConverter.GetBytes(array.LongCount()),
                ..array.Select(BitConverter.GetBytes).SelectMany(x => x)
            ];
        }
        
        public static IEnumerable<byte> SerializeArray(IEnumerable<ushort> array)
        {
            return [
                ..BitConverter.GetBytes(array.LongCount()),
                ..array.Select(BitConverter.GetBytes).SelectMany(x => x)
            ];
        }
        
        public static IEnumerable<byte> SerializeArray(IEnumerable<uint> array)
        {
            return [
                ..BitConverter.GetBytes(checked((uint)array.Count())),
                ..array.Select(BitConverter.GetBytes).SelectMany(x => x)
            ];
        }
    }
}
