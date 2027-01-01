//! Memanggang klip menjadi matriks per tulang (`SENI-7`).

use crate::ArtError;
use crate::math::{Mat, half};
use crate::recipe::{ClipRecipe, Rig, Track, Vec3};
use kala_data::{BONES, CLIP_FPS, Clip, ClipRows, POSE_TEXELS, Skeleton};

/// Nilai di antara dua kunci, diperhalus supaya gerakannya tidak patah.
fn sample(keys: &[(f32, Vec3)], time: f32, once: bool) -> Vec3 {
    let Some(first) = keys.first() else { return [0.0; 3] };
    let last = keys[keys.len() - 1];
    let next = keys.iter().position(|(at, _)| *at > time);
    let (from, to) = match next {
        Some(0) if once => return first.1,
        None if once => return last.1,
        // Klip berulang: setelah kunci terakhir kembali ke kunci pertama.
        Some(0) => ((last.0 - 1.0, last.1), *first),
        None => (last, (first.0 + 1.0, first.1)),
        Some(index) => (keys[index - 1], keys[index]),
    };
    let part = ((time - from.0) / (to.0 - from.0).max(1.0e-6)).clamp(0.0, 1.0);
    let smooth = part * part * (3.0 - 2.0 * part);
    std::array::from_fn(|axis| from.1[axis] + (to.1[axis] - from.1[axis]) * smooth)
}

impl Rig {
    fn check(&self) -> Result<(), ArtError> {
        if self.bones.len() != BONES {
            return Err(ArtError::new(&self.id, format!("punya {} tulang, seharusnya {BONES}", self.bones.len())));
        }
        if self.clips.len() != Clip::COUNT {
            return Err(ArtError::new(
                &self.id,
                format!("punya {} klip, seharusnya {}", self.clips.len(), Clip::COUNT),
            ));
        }
        for (index, bone) in self.bones.iter().enumerate() {
            let parent = self.bone(&bone.parent);
            // Induk ditulis lebih dulu, jadi satu putaran cukup untuk menghitung semua tulang.
            if !bone.parent.is_empty() && parent.is_none_or(|parent| parent >= index) {
                return Err(ArtError::new(&self.id, format!("induk tulang {} belum ada", bone.id)));
            }
        }
        let known = |track: &Track| {
            self.bone(&track.bone).is_some() && track.like.as_ref().is_none_or(|(bone, _)| self.bone(bone).is_some())
        };
        for clip in &self.clips {
            if let Some(track) = clip.tracks.iter().find(|track| !known(track)) {
                return Err(ArtError::new(&self.id, format!("klip menggerakkan tulang {} yang tidak ada", track.bone)));
            }
        }
        if self.stride.iter().any(|stride| *stride < 0.1) {
            return Err(ArtError::new(&self.id, "stride belum diisi"));
        }
        match self.rest.iter().find(|(bone, _)| self.bone(bone).is_none()) {
            Some((bone, _)) => Err(ArtError::new(&self.id, format!("rest menyebut tulang {bone} yang tidak ada"))),
            None => Ok(()),
        }
    }

    /// Matriks semua tulang pada satu waktu, dari posisi berdiri tegak ke posenya.
    pub fn pose(&self, clip: &ClipRecipe, time: f32) -> Vec<Mat> {
        let mut world: Vec<Mat> = Vec::with_capacity(self.bones.len());
        for bone in &self.bones {
            let (mut turn, mut shift) = ([0.0; 3], [0.0; 3]);
            if let Some((_, rest)) = self.rest.iter().find(|(id, _)| *id == bone.id) {
                turn = *rest;
            }
            if let Some(track) = clip.tracks.iter().find(|track| track.bone == bone.id) {
                let (source, time) = match &track.like {
                    Some((other, late)) => {
                        let time = if clip.once { (time + late).min(1.0) } else { (time + late).fract() };
                        (clip.tracks.iter().find(|track| track.bone == *other).unwrap_or(track), time)
                    }
                    None => (track, time),
                };
                if !source.turn.is_empty() {
                    turn = sample(&source.turn, time, clip.once);
                    if track.like.is_some() {
                        // Sisi seberang: putaran ke samping berbalik arah.
                        turn = [turn[0], -turn[1], -turn[2]];
                    }
                }
                shift = sample(&source.shift, time, clip.once);
                turn[0] += source.spin * time;
                turn = std::array::from_fn(|axis| turn[axis] + source.whirl[axis] * time);
            }
            let parent = self.bone(&bone.parent);
            let origin = parent.map_or([0.0; 3], |parent| self.bones[parent].at);
            let offset: Vec3 = std::array::from_fn(|axis| bone.at[axis] - origin[axis] + shift[axis]);
            let local = Mat::shift(offset).times(Mat::turn(turn));
            world.push(parent.map_or(local, |parent| world[parent].times(local)));
        }
        let hidden = |bone: &str| clip.tracks.iter().any(|track| track.hidden && track.bone == bone);
        let placed = world.iter().zip(&self.bones).map(|(mat, bone)| {
            // Yang tersembunyi dikempiskan ke satu titik. Tanah tidak menutupi benda di bawahnya.
            if hidden(&bone.id) { Mat::NONE } else { mat.times(Mat::shift(bone.at.map(|value| -value))) }
        });
        placed.collect()
    }

    /// Menambah semua klip ke tekstur pose.
    pub fn bake(&self, poses: &mut Vec<u16>) -> Result<Skeleton, ArtError> {
        self.check()?;
        let mut clips = [ClipRows::default(); Clip::COUNT];
        for (clip, rows) in self.clips.iter().zip(&mut clips) {
            let steps = (clip.seconds * CLIP_FPS as f32).round().max(1.0) as u16;
            let frames = if clip.once { steps + 1 } else { steps };
            *rows = ClipRows { first: (poses.len() / (POSE_TEXELS * 4)) as u16, frames, loops: !clip.once };
            for frame in 0..frames {
                let pose = self.pose(clip, f32::from(frame) / f32::from(steps));
                poses.extend(pose.iter().flat_map(|mat| mat.0.iter().flatten().map(|value| half(*value))));
            }
        }
        Ok(Skeleton { id: self.id.clone(), stride: self.stride, flight: self.flight, clips })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::Bone;

    #[test]
    fn seni_7_copied_movement_stays_put_at_the_end_of_a_single_run() {
        let bone = |id: &str, parent: &str| Bone { id: id.into(), parent: parent.into(), at: [0.0; 3] };
        let track = |bone: &str, turn: Vec<(f32, Vec3)>, like: Option<(String, f32)>| Track {
            bone: bone.into(),
            turn,
            shift: Vec::new(),
            spin: 0.0,
            whirl: [0.0; 3],
            like,
            hidden: false,
        };
        let fall = vec![(0.0, [0.0; 3]), (1.0, [90.0, 0.0, 0.0])];
        let clip = ClipRecipe {
            seconds: 1.0,
            once: true,
            tracks: vec![track("right", fall, None), track("left", Vec::new(), Some(("right".into(), 0.0)))],
        };
        let rig = Rig {
            id: "uji".into(),
            stride: [1.0; 2],
            flight: [0.0; 2],
            base: String::new(),
            moved: Vec::new(),
            bones: vec![bone("root", ""), bone("right", "root"), bone("left", "root")],
            rest: Vec::new(),
            clips: Vec::new(),
            still: Vec::new(),
            swap: Vec::new(),
        };
        let pose = rig.pose(&clip, 1.0);
        assert_eq!(pose[1], pose[2]);
    }
}
