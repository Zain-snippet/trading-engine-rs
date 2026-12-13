import { BrowserRouter, Routes, Route } from 'react-router-dom';
import Terminal from './pages/Terminal';
import Telemetry from './pages/Telemetry';
import StrategyLab from './pages/StrategyLab';
import PortfolioLedger from './pages/PortfolioLedger';
import Hero from './pages/Hero';
import Layout from './components/Layout';

export default function App() {
  return (
    <BrowserRouter>
      <Layout>
        <Routes>
          <Route path="/" element={<Hero />} />
          <Route path="/terminal" element={<Terminal />} />
          <Route path="/telemetry" element={<Telemetry />} />
          <Route path="/strategy-lab" element={<StrategyLab />} />
          <Route path="/portfolio" element={<PortfolioLedger />} />
        </Routes>
      </Layout>
    </BrowserRouter>
  );
}