package io.nightworks.lunarlight.compile;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassVisitor;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;
import run.endive.build.time.compiler.GeneratorMain;

/**
 * Compiles the engine's module to JVM bytecode as Endive's own command does, takes one thing out
 * of it, and has it found in an application that is shrunk.
 *
 * <p>The bytecode asks at every loop and every indirect call whether its thread is interrupted, and
 * breaks off where it is. One engine serves the whole process, so a cancelled task on one thread
 * would take what every other thread holds in it. A call here is as long as what it is handed, so
 * an interrupt is left for the caller to find, as Java's own readers leave it.
 */
final class CompileEngine {
    private static final String ASKED = "checkInterruption";

    private CompileEngine() {}

    /** Takes what {@code GeneratorMain} does: the module, its name, and where to write. */
    public static void main(String[] arguments) throws IOException {
        GeneratorMain.main(arguments);
        String shaded = (arguments[1] + "MachineShaded").replace('.', '/') + ".class";
        Path shared = Path.of(arguments[2], shaded);
        Files.write(shared, uninterrupted(Files.readAllBytes(shared)));
        found(arguments[1], Path.of(arguments[3]));
    }

    /**
     * Has the class find what is left of its module by the whole path of it. It asks for the file
     * beside itself, which is another place once an application is shrunk, as R8 moves a class to
     * a package of its own and no file with it.
     */
    private static void found(String module, Path sources) throws IOException {
        Path source = sources.resolve(module.replace('.', '/') + ".java");
        String written = Files.readString(source);
        String beside = '"' + module.substring(module.lastIndexOf('.') + 1) + ".meta\"";
        if (!written.contains(beside)) {
            throw new IllegalStateException("the compiler asks for no " + beside + " any more");
        }
        String whole = "\"/" + module.replace('.', '/') + ".meta\"";
        Files.writeString(source, written.replace(beside, whole));
    }

    private static byte[] uninterrupted(byte[] compiled) {
        ClassReader reader = new ClassReader(compiled);
        ClassWriter writer = new ClassWriter(0);
        boolean[] found = new boolean[1];
        reader.accept(
                new ClassVisitor(Opcodes.ASM9, writer) {
                    @Override
                    public MethodVisitor visitMethod(
                            int access,
                            String name,
                            String descriptor,
                            String signature,
                            String[] exceptions) {
                        MethodVisitor method =
                                super.visitMethod(access, name, descriptor, signature, exceptions);
                        if (!name.equals(ASKED)) {
                            return method;
                        }
                        found[0] = true;
                        method.visitCode();
                        method.visitInsn(Opcodes.RETURN);
                        method.visitMaxs(0, 0);
                        method.visitEnd();
                        // Nothing of the method there was is written.
                        return null;
                    }
                },
                0);
        if (!found[0]) {
            throw new IllegalStateException("the compiler writes no " + ASKED + " any more");
        }
        return writer.toByteArray();
    }
}
