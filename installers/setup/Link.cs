using System;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Animation;

namespace Hesper
{
    /// The H of the logo, wide enough to join two computers. This PC is the first side: it fills with light
    /// as far as the installation really is.
    class Link : FrameworkElement
    {
        static DependencyProperty Make(string name, double first)
        {
            return DependencyProperty.Register(name, typeof(double), typeof(Link), new FrameworkPropertyMetadata(first, FrameworkPropertyMetadataOptions.AffectsRender));
        }
        public static readonly DependencyProperty WideProperty = Make("Wide", 1);     // 0: as narrow as in the logo
        public static readonly DependencyProperty FillProperty = Make("Fill", 0);     // Light in the first side
        public static readonly DependencyProperty ReachProperty = Make("Reach", 0);   // How far both sides reach out
        public static readonly DependencyProperty BreathProperty = Make("Breath", 0); // Moves while there is work
        public static readonly DependencyProperty DotProperty = Make("Dot", 0);
        public static readonly DependencyProperty StemProperty = DependencyProperty.Register("Stem", typeof(Brush), typeof(Link), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender));
        public static readonly DependencyProperty DimProperty = DependencyProperty.Register("Dim", typeof(Brush), typeof(Link), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender));

        double Now(DependencyProperty p) { return (double)GetValue(p); }

        public void Move(DependencyProperty p, double to, double seconds, bool spring = false)
        {
            if (!Motion || seconds == 0) { BeginAnimation(p, null); SetValue(p, to); return; }
            IEasingFunction ease = spring ? (IEasingFunction)new BackEase { Amplitude = 0.6, EasingMode = EasingMode.EaseOut } : new QuinticEase { EasingMode = EasingMode.EaseOut };
            BeginAnimation(p, new DoubleAnimation(to, TimeSpan.FromSeconds(seconds)) { EasingFunction = ease });
        }

        /// Off when Windows animations are off, and for pictures.
        public static bool Motion = SystemParameters.ClientAreaAnimation;

        public void Breathe(bool on)
        {
            if (!on || !Motion) { BeginAnimation(BreathProperty, null); return; }
            BeginAnimation(BreathProperty, new DoubleAnimation(0, 1, TimeSpan.FromSeconds(1.5)) { AutoReverse = true, RepeatBehavior = RepeatBehavior.Forever, EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut } });
        }

        protected override void OnRender(DrawingContext d)
        {
            Brush stem = (Brush)GetValue(StemProperty), dim = (Brush)GetValue(DimProperty);
            double h = ActualHeight, side = h * 88 / 697;                      // Measures of the logo
            double tight = h * 468 / 697, w = tight + (ActualWidth - tight) * Now(WideProperty);
            double fill = Math.Max(0, Math.Min(1, Now(FillProperty)));
            d.DrawRectangle(dim, null, new Rect(0, 0, side, h));
            if (fill > 0) d.DrawRectangle(stem, null, new Rect(0, h * (1 - fill), side, h * fill));
            d.DrawRectangle(stem, null, new Rect(w - side, 0, side, h));
            double r = h * 82 / 697, gap = w / 2 - side - r * 2.2;
            double arm = Math.Max(0, gap * Now(ReachProperty) * (0.72 + 0.28 * Now(BreathProperty))), thin = Math.Max(2, h * 0.028);
            if (arm > 0.5)
            {
                d.DrawRectangle(fill > 0.5 ? stem : dim, null, new Rect(side, (h - thin) / 2, arm, thin));
                d.DrawRectangle(stem, null, new Rect(w - side - arm, (h - thin) / 2, arm, thin));
            }
            double dot = Now(DotProperty);
            if (dot > 0.01)
                d.DrawEllipse(new LinearGradientBrush(Color.FromRgb(0xF4, 0x72, 0xB6), Color.FromRgb(0xFB, 0x92, 0x3C), 45), null, new Point(w / 2, h / 2), r * dot, r * dot);
        }
    }
}
