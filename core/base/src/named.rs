/// A word out of a fixed few. In files it has the name it had in C#, and is found again however that is written.
pub trait Named: Copy + PartialEq + Sized + 'static {
    /// In the order of C#, where the first one is 0.
    const ALL: &'static [Self];
    fn name(self) -> &'static str;

    fn find(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|one| one.name().eq_ignore_ascii_case(name))
    }
}

/// Makes the enum with its names, and its JSON as .NET has it: written as a name, read as a name or a number.
macro_rules! named {
    ($(#[$about:meta])* pub enum $kind:ident { $($(#[$note:meta])* $one:ident),+ $(,)? }) => {
        $(#[$about])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $kind { $($(#[$note])* $one),+ }

        impl $crate::Named for $kind {
            const ALL: &'static [Self] = &[$(Self::$one),+];
            fn name(self) -> &'static str {
                match self { $(Self::$one => stringify!($one)),+ }
            }
        }

        impl serde::Serialize for $kind {
            fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                to.serialize_str($crate::Named::name(*self))
            }
        }

        impl<'de> serde::Deserialize<'de> for $kind {
            fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
                from.deserialize_any($crate::named::Reader(std::marker::PhantomData))
            }
        }
    };
}
pub(crate) use named;

pub(crate) struct Reader<T>(pub std::marker::PhantomData<T>);

impl<T: Named + Default> serde::de::Visitor<'_> for Reader<T> {
    type Value = T;

    fn expecting(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
        to.write_str("one of the known names")
    }

    fn visit_str<E: serde::de::Error>(self, name: &str) -> Result<T, E> {
        let name = name.trim();
        if let Some(one) = T::find(name) {
            return Ok(one);
        }
        match name.parse::<i32>() {
            Ok(number) => self.visit_i64(number.into()),
            Err(_) => Err(E::custom("not one of the known names")),
        }
    }

    /// .NET keeps a number without a name. Every reader puts the usual one in its place, so that happens here.
    fn visit_i64<E: serde::de::Error>(self, number: i64) -> Result<T, E> {
        if i32::try_from(number).is_err() {
            return Err(E::custom("not a number of a name"));
        }
        Ok(usize::try_from(number).ok().and_then(|at| T::ALL.get(at)).copied().unwrap_or_default())
    }

    fn visit_u64<E: serde::de::Error>(self, number: u64) -> Result<T, E> {
        self.visit_i64(i64::try_from(number).unwrap_or(i64::MAX))
    }
}
