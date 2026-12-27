package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.IOException;
import java.lang.reflect.AnnotatedArrayType;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.AnnotatedType;
import java.lang.reflect.Array;
import java.lang.reflect.Constructor;
import java.lang.reflect.Executable;
import java.lang.reflect.Field;
import java.lang.reflect.GenericArrayType;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.Proxy;
import java.lang.reflect.Type;
import java.net.JarURLConnection;
import java.net.URL;
import java.time.Clock;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.Enumeration;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;
import java.util.jar.JarEntry;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * Hands every public method and constructor of every package a null for each parameter that is not
 * {@code @Nullable}, and one within each list, array and map, so a method that is added cannot
 * forget to refuse it.
 *
 * <p>What it is refused by comes before anything else a method does, so an object nothing was put
 * in is enough to call it on, and to hand it beside the null.
 */
class NullsTest {
    private static final String ROOT = "io/nightworks/lunarlight";

    @Test
    void everyPublicMethodRefusesANullItsSignatureDoesNotAllow() throws Exception {
        List<String> let = new ArrayList<>();
        int asked = 0;
        for (Class<?> each : classes()) {
            for (Executable call : calls(each)) {
                AnnotatedType[] types = call.getAnnotatedParameterTypes();
                for (int at = 0; at < types.length; at++) {
                    for (Object broken : broken(types[at])) {
                        asked++;
                        String name = call.getParameters()[at].getName();
                        String said = said(call, at, broken);
                        if (!name.equals(said)) {
                            let.add(call + " at " + name + ": " + said);
                        }
                    }
                }
            }
        }
        assertEquals("", String.join("\n", let));
        assertTrue(asked > 400, "only " + asked + " parameters were found");
    }

    /** What the refusal of {@code broken} at {@code place} says, or what came in its place. */
    private static @Nullable String said(Executable call, int place, @Nullable Object broken)
            throws Exception {
        Class<?>[] types = call.getParameterTypes();
        Object[] arguments = new Object[types.length];
        for (int at = 0; at < types.length; at++) {
            arguments[at] = at == place ? broken : sample(types[at]);
        }
        try {
            if (call instanceof Constructor) {
                ((Constructor<?>) call).newInstance(arguments);
            } else {
                boolean owned = Modifier.isStatic(call.getModifiers());
                Object on = owned ? null : empty(call.getDeclaringClass());
                ((Method) call).invoke(on, arguments);
            }
            return "let through";
        } catch (InvocationTargetException refused) {
            Throwable cause = refused.getCause();
            return cause instanceof NullPointerException
                    ? cause.getMessage()
                    : String.valueOf(cause);
        }
    }

    /** Each value of {@code type} with a null in one place where the type allows none. */
    private static List<@Nullable Object> broken(AnnotatedType type) throws Exception {
        List<@Nullable Object> broken = new ArrayList<>();
        Class<?> raw = raw(type.getType());
        if (raw == null || raw.isPrimitive()) {
            return broken;
        }
        if (!type.isAnnotationPresent(Nullable.class)) {
            broken.add(null);
        }
        if (type instanceof AnnotatedArrayType) {
            AnnotatedType item = ((AnnotatedArrayType) type).getAnnotatedGenericComponentType();
            for (Object each : broken(item)) {
                Object array = Array.newInstance(raw.getComponentType(), 1);
                Array.set(array, 0, each);
                broken.add(array);
            }
        } else if (type instanceof AnnotatedParameterizedType) {
            AnnotatedType[] of =
                    ((AnnotatedParameterizedType) type).getAnnotatedActualTypeArguments();
            if (raw == Map.class) {
                for (Object key : broken(of[0])) {
                    broken.add(Collections.singletonMap(key, any(of[1])));
                }
                for (Object value : broken(of[1])) {
                    broken.add(Collections.singletonMap(any(of[0]), value));
                }
            } else if (Iterable.class.isAssignableFrom(raw)) {
                for (Object item : broken(of[0])) {
                    broken.add(Collections.singletonList(item));
                }
            }
        }
        return broken;
    }

    private static @Nullable Object any(AnnotatedType type) throws Exception {
        Class<?> raw = raw(type.getType());
        return raw == null ? "" : sample(raw);
    }

    /** The class of a type, or none for a type any class may be. */
    private static @Nullable Class<?> raw(Type type) {
        if (type instanceof Class) {
            return (Class<?>) type;
        }
        if (type instanceof ParameterizedType) {
            return (Class<?>) ((ParameterizedType) type).getRawType();
        }
        if (type instanceof GenericArrayType) {
            Class<?> item = raw(((GenericArrayType) type).getGenericComponentType());
            return item == null ? null : Array.newInstance(item, 0).getClass();
        }
        return null;
    }

    /** Something of {@code type}, which nothing is asked of. */
    private static Object sample(Class<?> type) throws Exception {
        if (type.isPrimitive()) {
            return Array.get(Array.newInstance(type, 1), 0);
        }
        if (type.isArray()) {
            return Array.newInstance(type.getComponentType(), 0);
        }
        if (type.isEnum()) {
            return type.getEnumConstants()[0];
        }
        if (type == Object.class || type == String.class) {
            return "";
        }
        if (type == Clock.class) {
            return Clock.systemUTC();
        }
        if (type == ZoneId.class) {
            return ZoneOffset.UTC;
        }
        if (type == Map.class) {
            return Collections.emptyMap();
        }
        if (type == List.class || type == Collection.class || type == Iterable.class) {
            return Collections.emptyList();
        }
        if (type.isInterface()) {
            return Proxy.newProxyInstance(
                    NullsTest.class.getClassLoader(),
                    new Class<?>[] {type},
                    (proxy, method, arguments) -> {
                        throw new IllegalStateException(method + " was asked");
                    });
        }
        return empty(type);
    }

    /** An object of {@code type} that no constructor put anything in. */
    private static Object empty(Class<?> type) throws Exception {
        // Asked by its name, as javac warns of the class wherever it is written.
        Field held = Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe");
        held.setAccessible(true);
        Object unsafe = held.get(null);
        return unsafe.getClass().getMethod("allocateInstance", Class.class).invoke(unsafe, type);
    }

    private static List<Executable> calls(Class<?> each) {
        List<Executable> calls = new ArrayList<>(List.of(each.getConstructors()));
        for (Method method : each.getDeclaredMethods()) {
            boolean own = !method.isSynthetic() && !method.getName().equals("equals");
            // A constant's own name is looked up by what the compiler writes.
            boolean written = !(each.isEnum() && method.getName().equals("valueOf"));
            if (own && written && Modifier.isPublic(method.getModifiers())) {
                calls.add(method);
            }
        }
        return calls;
    }

    /** Every public class of every package, but for those an application writes. */
    private static List<Class<?>> classes() throws Exception {
        TreeSet<String> names = new TreeSet<>();
        Enumeration<URL> roots = NullsTest.class.getClassLoader().getResources(ROOT);
        while (roots.hasMoreElements()) {
            URL root = roots.nextElement();
            if (root.getProtocol().equals("jar")) {
                JarURLConnection jar = (JarURLConnection) root.openConnection();
                Enumeration<JarEntry> entries = jar.getJarFile().entries();
                while (entries.hasMoreElements()) {
                    names.add(entries.nextElement().getName());
                }
            } else {
                walk(new File(root.toURI()), ROOT, names);
            }
        }
        List<Class<?>> classes = new ArrayList<>();
        for (String name : names) {
            boolean ours =
                    name.startsWith(ROOT + "/")
                            && name.endsWith(".class")
                            && !name.endsWith("package-info.class")
                            && !name.startsWith(ROOT + "/internal/")
                            && !name.startsWith(ROOT + "/vectors/");
            if (ours) {
                Class<?> each =
                        Class.forName(name.replace(".class", "").replace('/', '.'));
                if (Modifier.isPublic(each.getModifiers()) && !each.isInterface()) {
                    classes.add(each);
                }
            }
        }
        return classes;
    }

    private static void walk(File directory, String below, TreeSet<String> into)
            throws IOException {
        File[] files = directory.listFiles();
        if (files == null) {
            throw new IOException(directory + " cannot be read");
        }
        for (File file : files) {
            String name = below + "/" + file.getName();
            if (file.isDirectory()) {
                walk(file, name, into);
            } else {
                into.add(name);
            }
        }
    }
}
