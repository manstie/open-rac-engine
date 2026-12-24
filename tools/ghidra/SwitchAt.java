// Tells the decompiler where a switch goes when it can't work it out itself ("Could not
// recover jumptable"): the indirect jump at an address goes to the entries of a table of
// pointers. Run it as a -postScript before DecompileAt.java in the same headless run (not
// saved with -readOnly).
//
// args: <jr address hex> <table address hex> <entries> [and so on, in threes]
//@category open-rac-engine

import java.util.ArrayList;

import ghidra.app.cmd.function.CreateFunctionCmd;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.address.AddressSpace;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.Instruction;
import ghidra.program.model.pcode.JumpTable;
import ghidra.program.model.symbol.RefType;

public class SwitchAt extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        AddressSpace space = currentProgram.getAddressFactory().getDefaultAddressSpace();
        for (int i = 0; i + 2 < args.length; i += 3) {
            Address jump = space.getAddress(Long.parseLong(args[i], 16));
            Address table = space.getAddress(Long.parseLong(args[i + 1], 16));
            int entries = Integer.parseInt(args[i + 2]);
            Instruction instruction = getInstructionAt(jump);
            Function function = getFunctionContaining(jump);
            if (instruction == null || function == null) {
                printerr("no function's instruction at " + jump);
                continue;
            }
            ArrayList<Address> cases = new ArrayList<>();
            for (int n = 0; n < entries; n++) {
                Address to = space.getAddress(
                    Integer.toUnsignedLong(getInt(table.add(4L * n))));
                disassemble(to);
                instruction.addOperandReference(0, to, RefType.COMPUTED_JUMP,
                    ghidra.program.model.symbol.SourceType.USER_DEFINED);
                cases.add(to);
            }
            new JumpTable(jump, cases, true, 0).writeOverride(function);
            CreateFunctionCmd.fixupFunctionBody(currentProgram, function, monitor);
            println("switch at " + jump + ": " + cases);
        }
    }
}
