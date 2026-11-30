using Arc.Compiler.Circle;
using System.CommandLine;

var command = CommandBuilder.BuildCommand();
var parseResult = command.Parse(args);
if (parseResult.Errors.Count > 0)
{
    foreach (var error in parseResult.Errors)
        Console.Error.WriteLine(error.Message);
    return 1;
}
return await parseResult.InvokeAsync();
